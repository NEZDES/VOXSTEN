# CUDA FP32 live-recording failure: deferred cuDNN engines

Scope: fix CUDNN_FE failure 11 at the first GigaAM encoder Conv on RTX 2060,
starting from `3b7e332`. This is not a HARVEST release-gate run.

## Reproduction and cause

The previous `3b7e332` test used INT8, not the reported FP32 model, and omitted
131 frames. With the verified FP32 model (`v3_e2e_ctc.onnx`, pinned SHA-256
`377701bd33568f4733feec2db5b2dc12544fd09a5a5dfa69ccf55d161f84027a`),
the native Windows test reproduced the reported failure at 131 frames.
Immediately before CUDNN_FE failure 11, cuDNN reported:

    Could not locate cudnn_engines_tensor_ir64_9.dll.

The DLL existed in the isolated runtime directory. The explicit preload list
omitted both that DLL and `cudnn_ext64_9.dll`. Loading other DLLs with
LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR only affects that load; it does not retain the
runtime directory for cuDNN's later, deferred DLL lookup. Absolute-path loading
of both omitted DLLs succeeded. Adding them to the required/preloaded list
changed the FP32 test from failure to success without changing weights, CUDA EP
options, input shapes, or the runtime version. One production CUDA fix iteration.

The ASR session is created and used on the live inference thread. Microphone and
system scanners share it sequentially. No evidence supported adding extra model
sessions, blocking FP32 by total VRAM, padding audio, or changing CUDA algorithms.
The failure reproduced and the fix passed despite high desktop VRAM occupancy.

## Native evidence

Host: Windows x64, RTX 2060 6 GiB, driver 610.74.
Build/evidence directory: `G:\Dev\iris-builds\voxsten-cuda-live-3b7e332`.
Builds and Cargo caches are on G:. No user profile was modified.

- `fp32-baseline.log`: FP32, cuDNN 9.28.1.4, CUDA EP, failure at 131 frames.
- `fp32-fix1.log`: same runtime/model; 131/259/336/423/131 frames pass,
  provider CUDAExecutionProvider, fallback None.
- `fp32-pinned926.log`: pinned cuDNN 9.26.1.1 also passes those shapes.
- `storage-fix1.log`: 42 storage tests pass, including new archive preservation
  and cancellation regressions.
- `cudnn-contract.log`: missing either deferred engine rejects the runtime.
- `cuda-live-model-matrix.log`: FP32, E2E INT8 and v3 CTC INT8 each emit 13
  segments per track through the live loader, VAD, feature extraction and two
  sequential scanners. The first run's multilingual profile assertion used an
  E2E-specific node name and failed after inference; it was corrected, not
  treated as an inference failure or a successful full test.
- `cuda-live-multilingual.log`: the corrected test passes for multilingual INT8,
  13 segments per track. Successful earlier model legs were not rerun.

The live-pipeline test feeds the public fixture into both scanners; it is not a
physical microphone/system-capture recording. ORT first-run profiles are retained
under `qa/ort-profiles`:

| Model | CUDA node events | CPU node events | Runtime CPU fallback |
| --- | ---: | ---: | --- |
| v3_e2e_ctc.fp32 | 1230 | 346 | None |
| v3_e2e_ctc.int8 | 2127 | 688 | None |
| v3_ctc.int8 | 2127 | 688 | None |
| multilingual_ctc.int8 | 2145 | 633 | None |

FP32's failing first Conv is confirmed on CUDA. INT8 ConvInteger operators are
assigned to CPU by ORT graph partitioning; these are hybrid graphs, NOT pure-GPU
execution. GPU-only still refuses whole-session CPU fallback after a CUDA error;
this patch does not change that policy or hide CPU node assignments. Uninstalled
variants (including v3 CTC FP32 and multilingual large) were not downloaded/tested.

## Audio preservation

Capture finalization already commits archive files before handling an ASR error.
The failure path previously marked the history row failed without linking its
archive. Both Tauri and native-service finalizers now persist duration/audio_path
with the error, preserving existing transcript segments and cancellation priority.
No automatic retry, transcript reset, or cleanup of failed-session audio was added.

## Re-run only when needed

On Windows, with isolated verified models and runtime:

    cargo test --locked --manifest-path src-tauri/Cargo.toml --no-default-features --features flutter-bridge --lib cuda_runtime_live_verify_and_gpu_only_asr -- --ignored --nocapture
    cargo test --locked --manifest-path src-tauri/Cargo.toml --no-default-features --features flutter-bridge --lib cuda_live_mixed_tracks_use_selected_model_without_fallback -- --ignored --nocapture

Set `GIGAAM_TEST_MODELS`, `VOXSTEN_CUDA_TEST_APPDATA`; the Conv test defaults to
`v3_e2e_ctc.onnx`, overridable via `VOXSTEN_CUDA_TEST_MODEL`. The live test accepts
a comma-separated `VOXSTEN_CUDA_TEST_VARIANTS`. Keep logs local, use Context Mode
for bounded extraction, and never index private recordings/transcripts.
