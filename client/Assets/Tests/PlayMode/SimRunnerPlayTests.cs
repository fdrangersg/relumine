using System.Collections;
using NUnit.Framework;
using Relumine.Game;
using Relumine.Native;
using UnityEngine;
using UnityEngine.TestTools;

namespace Relumine.Tests
{
    /// <summary>
    /// Smoke test for the thin shell: entering play mode starts the
    /// simulation, input reaches it, and the view follows the snapshots.
    /// </summary>
    public sealed class SimRunnerPlayTests
    {
        [UnityTest]
        public IEnumerator ViewFollowsSimulatedPlayer()
        {
            var root = GameObject.Find("Sim");
            Assert.IsNotNull(root, "GameBootstrap should create the Sim object on play");
            var runner = root.GetComponent<SimRunner>();

            // Let the view create the player's objects.
            yield return null;
            yield return null;
            var view = root.transform.Find("Entity 1");
            Assert.IsNotNull(view, "WorldView should create a view for entity 1");
            Assert.IsNotNull(root.transform.Find("Floor"));

            var startTick = runner.Tick;
            var startSimX = runner.Current[0].X;
            var startViewX = view.position.x;

            // Wait on wall-clock time, not a frame count: without vsync (batch
            // mode) hundreds of frames can render between two ticks.
            runner.InputOverride = () => Buttons.Right;
            var deadline = Time.realtimeSinceStartup + 10f;
            while (runner.Tick < startTick + 30 && Time.realtimeSinceStartup < deadline)
            {
                yield return null;
            }

            yield return null;
            runner.InputOverride = null;

            Assert.GreaterOrEqual(runner.Tick, startTick + 30, "simulation should keep ticking");
            Assert.Greater(runner.Current[0].X, startSimX, "input should move the player");
            Assert.Greater(view.position.x, startViewX, "view should follow the snapshot");

            var expectedX = Fixed.ToFloat(runner.Current[0].X) / WorldView.PixelsPerUnit;
            var previousX = Fixed.ToFloat(runner.Previous[0].X) / WorldView.PixelsPerUnit;
            Assert.That(view.position.x, Is.InRange(previousX - 0.001f, expectedX + 0.001f),
                "view should sit between the two latest snapshots");
        }

        [UnityTest]
        public IEnumerator AttackReachesTheDummyAndTheView()
        {
            var root = GameObject.Find("Sim");
            Assert.IsNotNull(root, "GameBootstrap should create the Sim object on play");
            var runner = root.GetComponent<SimRunner>();
            yield return null;
            yield return null;

            Assert.GreaterOrEqual(runner.Current.Count, 2, "the shipped data should spawn a dummy");
            Assert.IsNotNull(root.transform.Find("Entity 2"), "WorldView should create a view for the dummy");
            Assert.Greater(runner.DebugBoxes.Count, 0, "debug boxes should be collected by default");

            var hits = 0;
            void CountHits(SimEvent simEvent)
            {
                if (simEvent.Kind == (uint)SimEventKind.Hit)
                {
                    hits++;
                }
            }

            // Walk until the dummy is within reach of the first attack, then
            // tap attack. Either side of the dummy works.
            const int Reach = 60 << 16;
            runner.InputOverride = () =>
            {
                var hero = runner.Current[0];
                var dummy = runner.Current[1];
                if (hero.X < dummy.X - Reach)
                {
                    return Buttons.Right;
                }

                if (hero.X > dummy.X + Reach)
                {
                    return Buttons.Left;
                }

                var toward = hero.X <= dummy.X ? Buttons.Right : Buttons.Left;
                return runner.Tick % 6 == 0 ? toward | Buttons.Attack : Buttons.None;
            };
            runner.EventRaised += CountHits;

            var deadline = Time.realtimeSinceStartup + 15f;
            while (hits == 0 && Time.realtimeSinceStartup < deadline)
            {
                yield return null;
            }

            runner.EventRaised -= CountHits;
            runner.InputOverride = null;

            Assert.Greater(hits, 0, "an attack next to the dummy should raise a hit event");
            Assert.Less(runner.Current[1].Hp, runner.Current[1].MaxHp, "the hit should take hp off the dummy");
        }
    }
}
