#ifndef RUNNER_LAUNCH_MODE_H_
#define RUNNER_LAUNCH_MODE_H_

// Build-time launch mode for the Windows runner.
//
// CMake sets VOXSTEN_PRODUCTION_LAUNCH (see windows/CMakeLists.txt). A build
// that does not opt in is a preview build: it uses only the isolated,
// environment-gated Rust entrypoints. There is no runtime switch and no
// fallback between the two modes, because each mode opens a different profile.
#ifndef VOXSTEN_PRODUCTION_LAUNCH
#define VOXSTEN_PRODUCTION_LAUNCH 0
#endif

namespace voxsten {

/// True only when this runner was configured for the production launch.
inline constexpr bool kProductionLaunch = VOXSTEN_PRODUCTION_LAUNCH != 0;

/// Mode name reported to Dart over the `voxsten/launch` channel.
inline constexpr const char* kLaunchModeName =
    kProductionLaunch ? "production" : "preview";

/// Single-instance symbol matching this launch mode.
///
/// Preview and production resolve different profiles in Rust, so the runner
/// must never substitute the other mode's symbol when this one is missing.
inline constexpr const char* kSingleInstanceSymbol =
    kProductionLaunch ? "voxsten_check_single_instance_windows"
                      : "voxsten_check_single_instance";

}  // namespace voxsten

#endif  // RUNNER_LAUNCH_MODE_H_