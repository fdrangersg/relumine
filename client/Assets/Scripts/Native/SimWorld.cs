using System;
using System.Text;
using System.Threading;

namespace Relumine.Native
{
    /// <summary>
    /// Owns one native simulation world. All gameplay state lives on the
    /// native side; this class only forwards input and copies out snapshots
    /// and events. Not thread-safe: use from one thread.
    /// </summary>
    public sealed class SimWorld : IDisposable
    {
        private IntPtr _handle;
        private readonly PlayerInput[] _inputs = new PlayerInput[1];
        private EntitySnapshot[] _snapshots = new EntitySnapshot[32];
        private SimEvent[] _events = new SimEvent[32];
        private DebugBox[] _debugBoxes = new DebugBox[64];

        /// <summary>ABI version these bindings were written against.</summary>
        public static uint BindingAbiVersion => SimNative.AbiVersion;

        /// <summary>ABI version reported by the loaded native library.</summary>
        public static uint LibraryAbiVersion => SimNative.relumine_abi_version();

        /// <param name="data">JSON data tables, as bytes.</param>
        /// <param name="seed">Seed for the simulation's random generator.</param>
        public SimWorld(byte[] data, ulong seed)
        {
            if (data == null)
            {
                throw new ArgumentNullException(nameof(data));
            }

            Check(SimNative.relumine_world_create(
                data, (UIntPtr)data.Length, seed, SimNative.AbiVersion, out _handle));
        }

        /// <summary>Advances one tick with the given input for player slot 0.</summary>
        public void Step(PlayerInput input)
        {
            _inputs[0] = input;
            Check(SimNative.relumine_world_step(Handle, _inputs, (UIntPtr)_inputs.Length));
        }

        /// <summary>
        /// Current state of every entity, in id order. The returned span is
        /// only valid until the next call on this world.
        /// </summary>
        public ReadOnlySpan<EntitySnapshot> ReadSnapshot()
        {
            var handle = Handle;
            var status = SimNative.relumine_world_snapshot(
                handle, _snapshots, (UIntPtr)_snapshots.Length, out var count);
            if (status == (int)SimStatus.BufferTooSmall)
            {
                _snapshots = new EntitySnapshot[GrownCapacity(count)];
                status = SimNative.relumine_world_snapshot(
                    handle, _snapshots, (UIntPtr)_snapshots.Length, out count);
            }

            Check(status);
            return new ReadOnlySpan<EntitySnapshot>(_snapshots, 0, (int)count);
        }

        /// <summary>
        /// Takes all events raised since the last call, oldest first. The
        /// returned span is only valid until the next call on this world.
        /// </summary>
        public ReadOnlySpan<SimEvent> DrainEvents()
        {
            var handle = Handle;
            var status = SimNative.relumine_world_drain_events(
                handle, _events, (UIntPtr)_events.Length, out var count);
            if (status == (int)SimStatus.BufferTooSmall)
            {
                _events = new SimEvent[GrownCapacity(count)];
                status = SimNative.relumine_world_drain_events(
                    handle, _events, (UIntPtr)_events.Length, out count);
            }

            Check(status);
            return new ReadOnlySpan<SimEvent>(_events, 0, (int)count);
        }

        /// <summary>
        /// Every hurtbox and active hitbox in world space, for debug drawing.
        /// The returned span is only valid until the next call on this world.
        /// </summary>
        public ReadOnlySpan<DebugBox> ReadDebugBoxes()
        {
            var handle = Handle;
            var status = SimNative.relumine_world_debug_boxes(
                handle, _debugBoxes, (UIntPtr)_debugBoxes.Length, out var count);
            if (status == (int)SimStatus.BufferTooSmall)
            {
                _debugBoxes = new DebugBox[GrownCapacity(count)];
                status = SimNative.relumine_world_debug_boxes(
                    handle, _debugBoxes, (UIntPtr)_debugBoxes.Length, out count);
            }

            Check(status);
            return new ReadOnlySpan<DebugBox>(_debugBoxes, 0, (int)count);
        }

        /// <summary>
        /// Replaces the tuning data without resetting the world: positions,
        /// hp and states are kept, animations restart and an attack in
        /// progress is dropped. If the data is rejected the previous data
        /// stays in effect.
        /// </summary>
        public void ReloadData(byte[] data)
        {
            if (data == null)
            {
                throw new ArgumentNullException(nameof(data));
            }

            Check(SimNative.relumine_world_reload_data(Handle, data, (UIntPtr)data.Length));
        }

        public void Dispose()
        {
            Release();
            GC.SuppressFinalize(this);
        }

        ~SimWorld()
        {
            Release();
        }

        private IntPtr Handle
        {
            get
            {
                if (_handle == IntPtr.Zero)
                {
                    throw new ObjectDisposedException(nameof(SimWorld));
                }

                return _handle;
            }
        }

        private void Release()
        {
            var handle = Interlocked.Exchange(ref _handle, IntPtr.Zero);
            if (handle != IntPtr.Zero)
            {
                SimNative.relumine_world_destroy(handle);
            }
        }

        private static int GrownCapacity(UIntPtr required)
        {
            return Math.Max(checked((int)required), 1) * 2;
        }

        private static void Check(int status)
        {
            if (status != (int)SimStatus.Ok)
            {
                throw new SimException((SimStatus)status, LastError());
            }
        }

        private static string LastError()
        {
            var buffer = new byte[512];
            var length = checked((int)SimNative.relumine_last_error(buffer, (UIntPtr)buffer.Length));
            if (length > buffer.Length)
            {
                buffer = new byte[length];
                length = checked((int)SimNative.relumine_last_error(buffer, (UIntPtr)buffer.Length));
            }

            return Encoding.UTF8.GetString(buffer, 0, Math.Min(length, buffer.Length));
        }
    }
}
