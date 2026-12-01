#include <flutter/dart_project.h>
#include <flutter/flutter_view_controller.h>
#include <windows.h>

#include "flutter_window.h"
#include "launch_mode.h"
#include "utils.h"

namespace {

using CheckSingleInstanceFn = int(__cdecl*)();

int CheckSingleInstanceWithCore() {
  HMODULE core = ::LoadLibraryExW(L"gigaam_desktop_lib.dll", nullptr,
                                 LOAD_LIBRARY_SEARCH_APPLICATION_DIR |
                                     LOAD_LIBRARY_SEARCH_SYSTEM32);
  if (!core) {
    return 1;
  }
  // Exact symbol for this build launch mode; never fall back to the other
  // mode symbol, because each mode resolves a different profile.
  auto check = reinterpret_cast<CheckSingleInstanceFn>(
      ::GetProcAddress(core, voxsten::kSingleInstanceSymbol));
  if (!check) {
    return 1;
  }
  return check();
}

}  // namespace

int APIENTRY wWinMain(_In_ HINSTANCE instance, _In_opt_ HINSTANCE prev,
                      _In_ wchar_t *command_line, _In_ int show_command) {
  // Attach to console when present (e.g., 'flutter run') or create a
  // new console when running with a debugger.
  if (!::AttachConsole(ATTACH_PARENT_PROCESS) && ::IsDebuggerPresent()) {
    CreateAndAttachConsole();
  }

  // Initialize COM, so that it is available for use in the library and/or
  // plugins.
  ::CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);

  // Enforce single instance before creating the Flutter window; secondary
  // instances notify the running instance via WM_COPYDATA and exit 0.
  if (CheckSingleInstanceWithCore() == 0) {
    ::CoUninitialize();
    return EXIT_SUCCESS;
  }

  flutter::DartProject project(L"data");

  std::vector<std::string> command_line_arguments =
      GetCommandLineArguments();

  project.set_dart_entrypoint_arguments(std::move(command_line_arguments));

  FlutterWindow window(project);
  Win32Window::Point origin(40, 40);
  Win32Window::Size size(1180, 760);
  if (!window.Create(L"V\u00D8XSTEN", origin, size)) {
    ::CoUninitialize();
    return EXIT_FAILURE;
  }
  window.SetQuitOnClose(true);

  ::MSG msg;
  while (::GetMessage(&msg, nullptr, 0, 0)) {
    ::TranslateMessage(&msg);
    ::DispatchMessage(&msg);
  }

  ::CoUninitialize();
  return EXIT_SUCCESS;
}
