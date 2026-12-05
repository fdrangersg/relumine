using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using NUnit.Framework;
using Relumine.Game;
using Relumine.Native;
using UnityEngine;

namespace Relumine.Tests
{
    /// <summary>
    /// Checks that the C# bindings agree with the native library. Gameplay
    /// rules are tested in crates/sim, not here; these tests only use enough
    /// behaviour to prove that data crosses the boundary intact.
    /// </summary>
    public sealed class SimBindingTests
    {
        private const int One = 1 << 16;

        // The same fixture the Rust tests use, so tuning data/game.json never
        // changes what these tests expect. In it the hero (kind 1) starts at
        // (100, 100) with a dummy (kind 2) at (160, 100); per tick the hero
        // walks 4 on X and 2 on Y, and a jump lasts 20 ticks.
        private static string BasicJson => File.ReadAllText(Path.GetFullPath(Path.Combine(
            Application.dataPath, "..", "..", "crates", "sim", "tests", "fixtures", "basic.json")));

        private static byte[] Basic => Encoding.UTF8.GetBytes(BasicJson);

        [Test]
        public void LibraryAbiVersionMatchesBindings()
        {
            Assert.AreEqual(SimWorld.BindingAbiVersion, SimWorld.LibraryAbiVersion);
        }

        [Test]
        public void StructLayoutsMatchNative()
        {
            Assert.AreEqual(4, Marshal.SizeOf<PlayerInput>());

            Assert.AreEqual(36, Marshal.SizeOf<EntitySnapshot>());
            Assert.AreEqual(0, Offset<EntitySnapshot>(nameof(EntitySnapshot.Id)));
            Assert.AreEqual(4, Offset<EntitySnapshot>(nameof(EntitySnapshot.X)));
            Assert.AreEqual(8, Offset<EntitySnapshot>(nameof(EntitySnapshot.Y)));
            Assert.AreEqual(12, Offset<EntitySnapshot>(nameof(EntitySnapshot.Z)));
            Assert.AreEqual(16, Offset<EntitySnapshot>(nameof(EntitySnapshot.Hp)));
            Assert.AreEqual(20, Offset<EntitySnapshot>(nameof(EntitySnapshot.MaxHp)));
            Assert.AreEqual(24, Offset<EntitySnapshot>(nameof(EntitySnapshot.Kind)));
            Assert.AreEqual(26, Offset<EntitySnapshot>(nameof(EntitySnapshot.Anim)));
            Assert.AreEqual(28, Offset<EntitySnapshot>(nameof(EntitySnapshot.Frame)));
            Assert.AreEqual(30, Offset<EntitySnapshot>(nameof(EntitySnapshot.Hitstop)));
            Assert.AreEqual(32, Offset<EntitySnapshot>(nameof(EntitySnapshot.State)));
            Assert.AreEqual(33, Offset<EntitySnapshot>(nameof(EntitySnapshot.Facing)));
            Assert.AreEqual(34, Offset<EntitySnapshot>(nameof(EntitySnapshot.Reserved)));

            Assert.AreEqual(36, Marshal.SizeOf<SimEvent>());
            Assert.AreEqual(0, Offset<SimEvent>(nameof(SimEvent.Tick)));
            Assert.AreEqual(4, Offset<SimEvent>(nameof(SimEvent.Kind)));
            Assert.AreEqual(8, Offset<SimEvent>(nameof(SimEvent.Entity)));
            Assert.AreEqual(12, Offset<SimEvent>(nameof(SimEvent.Other)));
            Assert.AreEqual(16, Offset<SimEvent>(nameof(SimEvent.Value)));
            Assert.AreEqual(20, Offset<SimEvent>(nameof(SimEvent.Param)));
            Assert.AreEqual(24, Offset<SimEvent>(nameof(SimEvent.X)));
            Assert.AreEqual(28, Offset<SimEvent>(nameof(SimEvent.Y)));
            Assert.AreEqual(32, Offset<SimEvent>(nameof(SimEvent.Z)));

            Assert.AreEqual(32, Marshal.SizeOf<DebugBox>());
            Assert.AreEqual(0, Offset<DebugBox>(nameof(DebugBox.Entity)));
            Assert.AreEqual(4, Offset<DebugBox>(nameof(DebugBox.Kind)));
            Assert.AreEqual(8, Offset<DebugBox>(nameof(DebugBox.XMin)));
            Assert.AreEqual(12, Offset<DebugBox>(nameof(DebugBox.XMax)));
            Assert.AreEqual(16, Offset<DebugBox>(nameof(DebugBox.ZMin)));
            Assert.AreEqual(20, Offset<DebugBox>(nameof(DebugBox.ZMax)));
            Assert.AreEqual(24, Offset<DebugBox>(nameof(DebugBox.Y)));
            Assert.AreEqual(28, Offset<DebugBox>(nameof(DebugBox.Depth)));
        }

        [Test]
        public void InitialSnapshotCarriesEveryField()
        {
            using var world = new SimWorld(Basic, 1);

            var snapshot = world.ReadSnapshot();
            Assert.AreEqual(2, snapshot.Length);

            var hero = snapshot[0];
            Assert.AreEqual(1u, hero.Id);
            Assert.AreEqual(100 * One, hero.X);
            Assert.AreEqual(100 * One, hero.Y);
            Assert.AreEqual(0, hero.Z);
            Assert.AreEqual(100, hero.Hp);
            Assert.AreEqual(100, hero.MaxHp);
            Assert.AreEqual(1, hero.Kind);
            Assert.AreEqual(1, hero.Anim);
            Assert.AreEqual(0, hero.Frame);
            Assert.AreEqual(0, hero.Hitstop);
            Assert.AreEqual((byte)SimState.Idle, hero.State);
            Assert.AreEqual(1, hero.Facing);
            Assert.AreEqual(0, hero.Reserved);

            var dummy = snapshot[1];
            Assert.AreEqual(2u, dummy.Id);
            Assert.AreEqual(160 * One, dummy.X);
            Assert.AreEqual(50, dummy.Hp);
            Assert.AreEqual(50, dummy.MaxHp);
            Assert.AreEqual(2, dummy.Kind);
            Assert.AreEqual(20, dummy.Anim);
            Assert.AreEqual(-1, dummy.Facing);
        }

        [Test]
        public void InputReachesTheSimulation()
        {
            using var world = new SimWorld(Basic, 1);

            for (var i = 0; i < 10; i++)
            {
                world.Step(new PlayerInput(Buttons.Left | Buttons.Down));
            }

            var hero = world.ReadSnapshot()[0];
            Assert.AreEqual(60 * One, hero.X);
            Assert.AreEqual(80 * One, hero.Y);
            Assert.AreEqual(-1, hero.Facing);
            Assert.AreEqual((byte)SimState.Walk, hero.State);
            Assert.AreEqual(2, hero.Anim);
            Assert.AreEqual(100f - 40f, Fixed.ToFloat(hero.X));
        }

        [Test]
        public void EventsAreDeliveredOnceInOrder()
        {
            using var world = new SimWorld(Basic, 1);

            // A jump with these numbers lands on the 21st tick.
            world.Step(new PlayerInput(Buttons.Jump));
            for (var i = 0; i < 20; i++)
            {
                world.Step(default);
            }

            var events = world.DrainEvents();
            Assert.AreEqual(2, events.Length);
            Assert.AreEqual(1u, events[0].Tick);
            Assert.AreEqual((uint)SimEventKind.Jumped, events[0].Kind);
            Assert.AreEqual(1u, events[0].Entity);
            Assert.AreEqual(21u, events[1].Tick);
            Assert.AreEqual((uint)SimEventKind.Landed, events[1].Kind);
            Assert.AreEqual(1u, events[1].Entity);

            Assert.AreEqual(0, world.DrainEvents().Length);
        }

        [Test]
        public void HitCrossesTheBoundaryIntact()
        {
            using var world = new SimWorld(Basic, 1);

            // The jab's active frame starts on the 4th tick and reaches the dummy.
            world.Step(new PlayerInput(Buttons.Attack));
            for (var i = 0; i < 3; i++)
            {
                world.Step(default);
            }

            var events = world.DrainEvents();
            Assert.AreEqual(1, events.Length);
            var hit = events[0];
            Assert.AreEqual(4u, hit.Tick);
            Assert.AreEqual((uint)SimEventKind.Hit, hit.Kind);
            Assert.AreEqual(2u, hit.Entity);
            Assert.AreEqual(1u, hit.Other);
            Assert.AreEqual(10, hit.Value);
            Assert.AreEqual(3, hit.Param);
            Assert.AreEqual(155 * One, hit.X);
            Assert.AreEqual(100 * One, hit.Y);
            Assert.AreEqual(55 * One, hit.Z);

            // Hero hurtbox, hero hitbox, dummy hurtbox.
            var boxes = world.ReadDebugBoxes();
            Assert.AreEqual(3, boxes.Length);
            Assert.AreEqual((uint)DebugBoxKind.Hurt, boxes[0].Kind);
            var hitBox = boxes[1];
            Assert.AreEqual(1u, hitBox.Entity);
            Assert.AreEqual((uint)DebugBoxKind.Hit, hitBox.Kind);
            Assert.AreEqual(110 * One, hitBox.XMin);
            Assert.AreEqual(170 * One, hitBox.XMax);
            Assert.AreEqual(40 * One, hitBox.ZMin);
            Assert.AreEqual(70 * One, hitBox.ZMax);
            Assert.AreEqual(100 * One, hitBox.Y);
            Assert.AreEqual(20 * One, hitBox.Depth);
            Assert.AreEqual(2u, boxes[2].Entity);

            var snapshot = world.ReadSnapshot();
            var hero = snapshot[0];
            Assert.AreEqual((byte)SimState.Attack, hero.State);
            Assert.AreEqual(10, hero.Anim);
            Assert.AreEqual(1, hero.Frame);
            Assert.AreEqual(3, hero.Hitstop);

            var dummy = snapshot[1];
            Assert.AreEqual(40, dummy.Hp);
            Assert.AreEqual(50, dummy.MaxHp);
            Assert.AreEqual(3, dummy.Hitstop);
            Assert.AreEqual((byte)SimState.Hurt, dummy.State);
            Assert.AreEqual(21, dummy.Anim);
            Assert.AreEqual(-1, dummy.Facing);
        }

        [Test]
        public void InvalidDataThrowsWithNativeMessage()
        {
            var exception = Assert.Throws<SimException>(
                () => new SimWorld(Encoding.UTF8.GetBytes("{}"), 1));

            Assert.AreEqual(SimStatus.InvalidData, exception.Status);
            StringAssert.Contains("format_version", exception.Message);
        }

        [Test]
        public void ReloadAppliesNewDataAndRejectsBadData()
        {
            using var world = new SimWorld(Basic, 1);

            var exception = Assert.Throws<SimException>(
                () => world.ReloadData(Encoding.UTF8.GetBytes("[]")));
            Assert.AreEqual(SimStatus.InvalidData, exception.Status);

            var original = BasicJson;
            var faster = original.Replace("\"walk_speed_x\": 240", "\"walk_speed_x\": 480");
            Assert.AreNotEqual(original, faster);
            world.ReloadData(Encoding.UTF8.GetBytes(faster));

            world.Step(new PlayerInput(Buttons.Right));
            Assert.AreEqual(108 * One, world.ReadSnapshot()[0].X);
        }

        [Test]
        public void DisposedWorldRefusesCalls()
        {
            var world = new SimWorld(Basic, 1);
            world.Dispose();
            world.Dispose();

            Assert.Throws<System.ObjectDisposedException>(() => world.Step(default));
            Assert.Throws<System.ObjectDisposedException>(() => world.ReadSnapshot());
            Assert.Throws<System.ObjectDisposedException>(() => world.ReadDebugBoxes());
        }

        [Test]
        public void ShippedDataFileLoads()
        {
            using var world = new SimWorld(GameDataFile.Read(), 1);
            Assert.GreaterOrEqual(world.ReadSnapshot().Length, 1);
        }

        private static int Offset<T>(string field)
        {
            return (int)Marshal.OffsetOf<T>(field);
        }
    }
}
