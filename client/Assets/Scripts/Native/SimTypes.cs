using System;
using System.Runtime.InteropServices;

namespace Relumine.Native
{
    // The structs in this file mirror #[repr(C)] structs in crates/sim. Field
    // order, types and meaning must stay identical on both sides; any change
    // bumps ABI_VERSION in crates/sim-ffi and SimNative.AbiVersion here.

    /// <summary>Button bits for <see cref="PlayerInput.Buttons"/>.</summary>
    [Flags]
    public enum Buttons : uint
    {
        None = 0,
        Left = 1 << 0,
        Right = 1 << 1,
        /// <summary>Walk away from the camera (+Y).</summary>
        Up = 1 << 2,
        /// <summary>Walk toward the camera (-Y).</summary>
        Down = 1 << 3,
        Jump = 1 << 4,
    }

    /// <summary>Buttons held by one player during one tick.</summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct PlayerInput
    {
        public uint Buttons;

        public PlayerInput(Buttons buttons)
        {
            Buttons = (uint)buttons;
        }
    }

    public enum SimAction : byte
    {
        Idle = 0,
        Walk = 1,
        Jump = 2,
    }

    /// <summary>Everything needed to draw one entity.</summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct EntitySnapshot
    {
        public uint Id;
        /// <summary>Position as raw Q16.16; see <see cref="Fixed.ToFloat"/>.</summary>
        public int X;
        /// <summary>Depth; larger is further from the camera.</summary>
        public int Y;
        /// <summary>Height above the ground.</summary>
        public int Z;
        /// <summary>+1 facing right, -1 facing left.</summary>
        public sbyte Facing;
        /// <summary>A <see cref="SimAction"/> value.</summary>
        public byte Action;
        /// <summary>Ticks spent in the current action, saturating.</summary>
        public ushort ActionTick;
    }

    public enum SimEventKind : uint
    {
        Jumped = 1,
        Landed = 2,
    }

    /// <summary>One-shot occurrence to react to with effects and sounds.</summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct SimEvent
    {
        /// <summary>Tick on which the event happened.</summary>
        public uint Tick;
        /// <summary>A <see cref="SimEventKind"/> value.</summary>
        public uint Kind;
        /// <summary>Id of the entity the event is about.</summary>
        public uint Entity;
    }

    /// <summary>Status codes returned by every native call.</summary>
    public enum SimStatus
    {
        Ok = 0,
        NullPointer = 1,
        AbiMismatch = 2,
        InvalidData = 3,
        BufferTooSmall = 4,
        Panic = 5,
    }

    /// <summary>Conversion from the simulation's Q16.16 values, for display only.</summary>
    public static class Fixed
    {
        public const float Scale = 1f / 65536f;

        public static float ToFloat(int raw)
        {
            return raw * Scale;
        }
    }

    public sealed class SimException : Exception
    {
        public SimStatus Status { get; }

        public SimException(SimStatus status, string message)
            : base($"{status}: {message}")
        {
            Status = status;
        }
    }
}
