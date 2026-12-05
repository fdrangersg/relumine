using System;
using System.Runtime.InteropServices;

namespace Relumine.Native
{
    /// <summary>
    /// Raw P/Invoke declarations for crates/sim-ffi. Must match that crate's
    /// exported functions exactly; use <see cref="SimWorld"/> instead of
    /// calling these directly.
    /// </summary>
    internal static class SimNative
    {
        // Resolves to Assets/Plugins/macOS/libsim_ffi.dylib.
        private const string Library = "sim_ffi";

        /// <summary>The ABI version these bindings were written against.</summary>
        public const uint AbiVersion = 2;

        [DllImport(Library)]
        public static extern uint relumine_abi_version();

        [DllImport(Library)]
        public static extern UIntPtr relumine_last_error([Out] byte[] buffer, UIntPtr capacity);

        [DllImport(Library)]
        public static extern int relumine_world_create(
            [In] byte[] data, UIntPtr dataLen, ulong seed, uint abiVersion, out IntPtr world);

        [DllImport(Library)]
        public static extern int relumine_world_destroy(IntPtr world);

        [DllImport(Library)]
        public static extern int relumine_world_step(
            IntPtr world, [In] PlayerInput[] inputs, UIntPtr inputCount);

        [DllImport(Library)]
        public static extern int relumine_world_snapshot(
            IntPtr world, [Out] EntitySnapshot[] buffer, UIntPtr capacity, out UIntPtr count);

        [DllImport(Library)]
        public static extern int relumine_world_drain_events(
            IntPtr world, [Out] SimEvent[] buffer, UIntPtr capacity, out UIntPtr count);

        [DllImport(Library)]
        public static extern int relumine_world_debug_boxes(
            IntPtr world, [Out] DebugBox[] buffer, UIntPtr capacity, out UIntPtr count);

        [DllImport(Library)]
        public static extern int relumine_world_reload_data(
            IntPtr world, [In] byte[] data, UIntPtr dataLen);
    }
}
