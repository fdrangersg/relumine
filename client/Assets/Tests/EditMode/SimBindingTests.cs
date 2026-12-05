using System.Runtime.InteropServices;
using System.Text;
using NUnit.Framework;
using Relumine.Game;
using Relumine.Native;

namespace Relumine.Tests
{
    /// <summary>
    /// Checks that the C# bindings agree with the native library. Gameplay
    /// rules are tested in crates/sim, not here; these tests only use enough
    /// behaviour to prove that data crosses the boundary intact.
    /// </summary>
    public sealed class SimBindingTests
    {
        // Mirrors crates/sim/tests/fixtures/basic.json. Per tick: walk 4 on X
        // and 2 on Y, jump speed 10, gravity 1.
        private const string BasicJson = @"{
            ""format_version"": 1,
            ""room"": { ""width"": 1000, ""depth"": 200 },
            ""player"": {
                ""spawn_x"": 100, ""spawn_y"": 100,
                ""walk_speed_x"": 240, ""walk_speed_y"": 120,
                ""jump_speed"": 600, ""gravity"": 3600
            }
        }";

        private const int One = 1 << 16;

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

            Assert.AreEqual(20, Marshal.SizeOf<EntitySnapshot>());
            Assert.AreEqual(0, Offset<EntitySnapshot>(nameof(EntitySnapshot.Id)));
            Assert.AreEqual(4, Offset<EntitySnapshot>(nameof(EntitySnapshot.X)));
            Assert.AreEqual(8, Offset<EntitySnapshot>(nameof(EntitySnapshot.Y)));
            Assert.AreEqual(12, Offset<EntitySnapshot>(nameof(EntitySnapshot.Z)));
            Assert.AreEqual(16, Offset<EntitySnapshot>(nameof(EntitySnapshot.Facing)));
            Assert.AreEqual(17, Offset<EntitySnapshot>(nameof(EntitySnapshot.Action)));
            Assert.AreEqual(18, Offset<EntitySnapshot>(nameof(EntitySnapshot.ActionTick)));

            Assert.AreEqual(12, Marshal.SizeOf<SimEvent>());
            Assert.AreEqual(0, Offset<SimEvent>(nameof(SimEvent.Tick)));
            Assert.AreEqual(4, Offset<SimEvent>(nameof(SimEvent.Kind)));
            Assert.AreEqual(8, Offset<SimEvent>(nameof(SimEvent.Entity)));
        }

        [Test]
        public void InitialSnapshotCarriesEveryField()
        {
            using var world = new SimWorld(Basic, 1);

            var snapshot = world.ReadSnapshot();
            Assert.AreEqual(1, snapshot.Length);
            Assert.AreEqual(1u, snapshot[0].Id);
            Assert.AreEqual(100 * One, snapshot[0].X);
            Assert.AreEqual(100 * One, snapshot[0].Y);
            Assert.AreEqual(0, snapshot[0].Z);
            Assert.AreEqual(1, snapshot[0].Facing);
            Assert.AreEqual((byte)SimAction.Idle, snapshot[0].Action);
            Assert.AreEqual(0, snapshot[0].ActionTick);
        }

        [Test]
        public void InputReachesTheSimulation()
        {
            using var world = new SimWorld(Basic, 1);

            for (var i = 0; i < 10; i++)
            {
                world.Step(new PlayerInput(Buttons.Left | Buttons.Down));
            }

            var player = world.ReadSnapshot()[0];
            Assert.AreEqual(60 * One, player.X);
            Assert.AreEqual(80 * One, player.Y);
            Assert.AreEqual(-1, player.Facing);
            Assert.AreEqual((byte)SimAction.Walk, player.Action);
            Assert.AreEqual(9, player.ActionTick);
            Assert.AreEqual(100f - 40f, Fixed.ToFloat(player.X));
        }

        [Test]
        public void EventsAreDeliveredOnceInOrder()
        {
            using var world = new SimWorld(Basic, 1);

            // A jump with these numbers lands on the 21st tick.
            for (var i = 0; i < 21; i++)
            {
                world.Step(new PlayerInput(Buttons.Jump));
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

            var faster = BasicJson.Replace("\"walk_speed_x\": 240", "\"walk_speed_x\": 480");
            Assert.AreNotEqual(BasicJson, faster);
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
        }

        [Test]
        public void ShippedDataFileLoads()
        {
            using var world = new SimWorld(GameDataFile.Read(), 1);
            Assert.AreEqual(1, world.ReadSnapshot().Length);
        }

        private static int Offset<T>(string field)
        {
            return (int)Marshal.OffsetOf<T>(field);
        }
    }
}
