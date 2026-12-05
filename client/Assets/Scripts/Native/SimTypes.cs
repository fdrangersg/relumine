using System;
using System.Runtime.InteropServices;

namespace Relumine.Native
{
    // The structs in this file mirror #[repr(C)] structs in crates/sim
    // (src/types.rs). Field order, types and meaning must stay identical on
    // both sides; any change bumps ABI_VERSION in crates/sim-ffi and
    // SimNative.AbiVersion here.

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
        Attack = 1 << 5,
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

    /// <summary>What an entity is doing; see <see cref="EntitySnapshot.State"/>.</summary>
    public enum SimState : byte
    {
        Idle = 0,
        Walk = 1,
        /// <summary>Airborne under its own control.</summary>
        Jump = 2,
        Attack = 3,
        /// <summary>Grounded hitstun.</summary>
        Hurt = 4,
        /// <summary>Airborne after being hit.</summary>
        Launched = 5,
        /// <summary>Lying on the ground.</summary>
        Down = 6,
        GetUp = 7,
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
        public int Hp;
        public int MaxHp;
        /// <summary>The id of the entity's kind in the data.</summary>
        public ushort Kind;
        /// <summary>The id of the current animation in the data.</summary>
        public ushort Anim;
        /// <summary>Index of the current frame within the animation.</summary>
        public ushort Frame;
        /// <summary>Remaining hitstop ticks; the entity is frozen while non-zero.</summary>
        public ushort Hitstop;
        /// <summary>A <see cref="SimState"/> value.</summary>
        public byte State;
        /// <summary>+1 facing right, -1 facing left.</summary>
        public sbyte Facing;
        /// <summary>Always zero.</summary>
        public ushort Reserved;
    }

    public enum SimEventKind : uint
    {
        /// <summary>Entity left the ground by jumping.</summary>
        Jumped = 1,
        /// <summary>Entity touched the ground after a jump or a launch.</summary>
        Landed = 2,
        /// <summary>
        /// Entity was hit by Other. Value is the damage, Param the hitstop in
        /// ticks, and X/Y/Z the contact point.
        /// </summary>
        Hit = 3,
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
        /// <summary>Id of a second entity involved, or 0.</summary>
        public uint Other;
        /// <summary>Meaning depends on Kind.</summary>
        public int Value;
        /// <summary>Meaning depends on Kind.</summary>
        public int Param;
        /// <summary>Where it happened, as raw Q16.16.</summary>
        public int X;
        public int Y;
        public int Z;
    }

    public enum DebugBoxKind : uint
    {
        Hurt = 1,
        Hit = 2,
    }

    /// <summary>A collision box in world space, for debug drawing only.</summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct DebugBox
    {
        /// <summary>Id of the entity the box belongs to.</summary>
        public uint Entity;
        /// <summary>A <see cref="DebugBoxKind"/> value.</summary>
        public uint Kind;
        /// <summary>Extents as raw Q16.16.</summary>
        public int XMin;
        public int XMax;
        public int ZMin;
        public int ZMax;
        /// <summary>Depth position of the owning entity.</summary>
        public int Y;
        /// <summary>For hit boxes, how far in depth the attack reaches.</summary>
        public int Depth;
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
