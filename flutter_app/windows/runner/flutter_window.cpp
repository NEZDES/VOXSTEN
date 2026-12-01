#include "flutter_window.h"

#include <flutter/method_channel.h>
#include <flutter/method_result_functions.h>
#include <flutter/standard_method_codec.h>
#include <flutter_windows.h>
#include <shellapi.h>

#include <cstdint>
#include <optional>
#include <string>

#include "flutter/generated_plugin_registrant.h"
#include "launch_mode.h"
#include "utils.h"

namespace {

constexpr UINT kVoxstenCloseReply = WM_APP + 1;

using SetMainHwndFn = void(__cdecl*)(intptr_t);
using NotifyDroppedFilesFn = int(__cdecl*)(const char*);

HMODULE GetCoreLibrary() {
  return ::GetModuleHandleW(L"gigaam_desktop_lib.dll");
}

void NotifyMainHwnd(HWND hwnd) {
  HMODULE core = GetCoreLibrary();
  if (!core) return;
  auto fn = reinterpret_cast<SetMainHwndFn>(
      ::GetProcAddress(core, "voxsten_set_main_hwnd"));
  if (fn) {
    fn(reinterpret_cast<intptr_t>(hwnd));
  }
}

std::string JsonEscape(const std::string& input) {
  std::string out;
  out.reserve(input.size() + 4);
  out.push_back('"');
  for (unsigned char c : input) {
    switch (c) {
      case '"':
        out += "\\\"";
        break;
      case '\\':
        out += "\\\\";
        break;
      case '\b':
        out += "\\b";
        break;
      case '\f':
        out += "\\f";
        break;
      case '\n':
        out += "\\n";
        break;
      case '\r':
        out += "\\r";
        break;
      case '\t':
        out += "\\t";
        break;
      default:
        if (c < 0x20) {
          char buf[7];
          snprintf(buf, sizeof(buf), "\\u%04x", c);
          out += buf;
        } else {
          out.push_back(static_cast<char>(c));
        }
        break;
    }
  }
  out.push_back('"');
  return out;
}

void ForwardDroppedFiles(HDROP hdrop) {
  UINT count = ::DragQueryFileW(hdrop, 0xFFFFFFFF, nullptr, 0);
  std::string json = "[";
  bool first = true;
  for (UINT i = 0; i < count; ++i) {
    UINT len = ::DragQueryFileW(hdrop, i, nullptr, 0);
    if (len == 0) continue;
    std::wstring wide(len + 1, L'\0');
    if (::DragQueryFileW(hdrop, i, wide.data(), len + 1) > 0) {
      std::string utf8 = Utf8FromUtf16(wide.c_str());
      if (!utf8.empty()) {
        if (!first) json.push_back(',');
        json += JsonEscape(utf8);
        first = false;
      }
    }
  }
  json.push_back(']');
  ::DragFinish(hdrop);

  HMODULE core = GetCoreLibrary();
  if (!core) return;
  auto notify = reinterpret_cast<NotifyDroppedFilesFn>(
      ::GetProcAddress(core, "voxsten_notify_dropped_files"));
  if (notify) {
    notify(json.c_str());
  }
}

}  // namespace

FlutterWindow::FlutterWindow(const flutter::DartProject& project)
    : project_(project) {}

FlutterWindow::~FlutterWindow() {}

bool FlutterWindow::OnCreate() {
  if (!Win32Window::OnCreate()) {
    return false;
  }

  RECT frame = GetClientArea();

  // The size here must match the window dimensions to avoid unnecessary surface
  // creation / destruction in the startup path.
  flutter_controller_ = std::make_unique<flutter::FlutterViewController>(
      frame.right - frame.left, frame.bottom - frame.top, project_);
  // Ensure that basic setup of the controller was successful.
  if (!flutter_controller_->engine() || !flutter_controller_->view()) {
    return false;
  }
  RegisterPlugins(flutter_controller_->engine());

  // Report the compile-time launch mode on `voxsten/launch`. This runs on the
  // platform thread inside window creation, before wWinMain enters its message
  // loop, so the handler is registered before the Dart isolate channel call can
  // be dispatched (Dart resolves the mode in initState, after the engine has
  // started). A runner that never registers the channel stays fail-closed
  // preview on the Dart side.
  {
    using Value = flutter::EncodableValue;
    flutter::MethodChannel<Value> launch_channel(
        flutter_controller_->engine()->messenger(), "voxsten/launch",
        &flutter::StandardMethodCodec::GetInstance());
    launch_channel.SetMethodCallHandler(
        [](const flutter::MethodCall<Value>& call,
           std::unique_ptr<flutter::MethodResult<Value>> result) {
          if (call.method_name() == "getLaunchMode") {
            result->Success(Value(std::string(voxsten::kLaunchModeName)));
          } else {
            result->NotImplemented();
          }
        });
  }
  SetChildContent(flutter_controller_->view()->GetNativeWindow());

  ::DragAcceptFiles(GetHandle(), TRUE);
  NotifyMainHwnd(GetHandle());

  flutter_controller_->engine()->SetNextFrameCallback([&]() {
    this->Show();
  });

  // Flutter can complete the first frame before the "show window" callback is
  // registered. The following call ensures a frame is pending to ensure the
  // window is shown. It is a no-op if the first frame hasn't completed yet.
  flutter_controller_->ForceRedraw();

  return true;
}

void FlutterWindow::OnDestroy() {
  NotifyMainHwnd(0);
  if (flutter_controller_) {
    flutter_controller_ = nullptr;
  }

  Win32Window::OnDestroy();
}

LRESULT
FlutterWindow::MessageHandler(HWND hwnd, UINT const message,
                              WPARAM const wparam,
                              LPARAM const lparam) noexcept {
  if (message == kVoxstenCloseReply) {
    if (close_pending_) {
      close_pending_ = false;
      if (wparam == TRUE) ::DestroyWindow(hwnd);
    }
    return 0;
  }
  if (message == WM_CLOSE && flutter_controller_) {
    if (close_pending_) return 0;
    close_pending_ = true;
    // Destroy on a later window message, not inside Flutter's reply stack.
    using Value = flutter::EncodableValue;
    flutter::MethodChannel<Value> channel(
        flutter_controller_->engine()->messenger(), "voxsten/window",
        &flutter::StandardMethodCodec::GetInstance());
    auto reply = [hwnd](bool approved) {
      ::PostMessageW(hwnd, kVoxstenCloseReply, approved ? TRUE : FALSE, 0);
    };
    channel.InvokeMethod("close", nullptr,
        std::make_unique<flutter::MethodResultFunctions<Value>>(
            [reply](const Value* result) {
              const bool* approved = result ? std::get_if<bool>(result) : nullptr;
              reply(approved && *approved);
            },
            [reply](const std::string&, const std::string&, const Value*) {
              reply(false);
            },
            [reply]() { reply(false); }));
    return 0;
  }

  // Give Flutter, including plugins, an opportunity to handle window messages.
  if (flutter_controller_) {
    std::optional<LRESULT> result =
        flutter_controller_->HandleTopLevelWindowProc(hwnd, message, wparam,
                                                      lparam);
    if (result) {
      return *result;
    }
  }

  switch (message) {
    case WM_FONTCHANGE:
      flutter_controller_->engine()->ReloadSystemFonts();
      break;
    case WM_DROPFILES:
      ForwardDroppedFiles(reinterpret_cast<HDROP>(wparam));
      return 0;
    case WM_GETMINMAXINFO: {
      auto* mmi = reinterpret_cast<MINMAXINFO*>(lparam);
      UINT dpi = FlutterDesktopGetDpiForMonitor(
          ::MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST));
      double scale = dpi > 0 ? (dpi / 96.0) : 1.0;
      mmi->ptMinTrackSize.x = static_cast<LONG>(900 * scale);
      mmi->ptMinTrackSize.y = static_cast<LONG>(600 * scale);
      return 0;
    }
  }

  return Win32Window::MessageHandler(hwnd, message, wparam, lparam);
}
