using System;
using System.Collections.Generic;
using Relumine.Native;
using UnityEngine;

namespace Relumine.Game
{
    /// <summary>
    /// Drives the native simulation at a fixed 60 ticks per second and keeps
    /// the two most recent snapshots so views can interpolate between them.
    /// Holds no gameplay state of its own.
    /// </summary>
    public sealed class SimRunner : MonoBehaviour
    {
        public const float TickSeconds = 1f / 60f;

        // Cap on simulated time per rendered frame, so a long hitch does not
        // turn into a burst of catch-up ticks.
        private const float MaxFrameSeconds = 0.25f;

        /// <summary>When set, replaces device input. Used by tests.</summary>
        public Func<Buttons> InputOverride;

        /// <summary>Raised once per simulation event, in order.</summary>
        public event Action<SimEvent> EventRaised;

        /// <summary>Raised after <see cref="Data"/> is replaced by a reload.</summary>
        public event Action DataReloaded;

        /// <summary>Number of ticks simulated so far.</summary>
        public uint Tick { get; private set; }

        /// <summary>Snapshot before the latest tick.</summary>
        public IReadOnlyList<EntitySnapshot> Previous => _previous;

        /// <summary>Snapshot after the latest tick.</summary>
        public IReadOnlyList<EntitySnapshot> Current => _current;

        /// <summary>How far the rendered frame is between Previous (0) and Current (1).</summary>
        public float Alpha { get; private set; }

        /// <summary>
        /// Hurtboxes and active hitboxes as of the latest tick. Only filled
        /// while <see cref="CollectDebugBoxes"/> is set.
        /// </summary>
        public IReadOnlyList<DebugBox> DebugBoxes => _debugBoxes;

        /// <summary>Whether to fetch debug boxes from the simulation every tick.</summary>
        public bool CollectDebugBoxes = true;

        /// <summary>The data most recently accepted by the simulation.</summary>
        public byte[] Data { get; private set; }

        private SimWorld _world;
        private List<EntitySnapshot> _previous = new List<EntitySnapshot>();
        private List<EntitySnapshot> _current = new List<EntitySnapshot>();
        private readonly List<DebugBox> _debugBoxes = new List<DebugBox>();
        private float _accumulator;
        private Buttons _latched;

        private void Awake()
        {
            Data = GameDataFile.Read();
            _world = new SimWorld(Data, (ulong)DateTime.UtcNow.Ticks);
            CopySnapshot(_current);
            CopySnapshot(_previous);
            CopyDebugBoxes();
        }

        private void OnDestroy()
        {
            _world?.Dispose();
            _world = null;
        }

        private void Update()
        {
            if (_world == null)
            {
                return;
            }

            if (GameInput.ReloadDataPressed())
            {
                ReloadData();
            }

            _latched |= GameInput.PressedThisFrame();
            _accumulator += Mathf.Min(Time.deltaTime, MaxFrameSeconds);
            while (_accumulator >= TickSeconds)
            {
                _accumulator -= TickSeconds;
                Step();
            }

            Alpha = _accumulator / TickSeconds;
        }

        /// <summary>
        /// Re-reads the data file and applies it without resetting the world.
        /// Invalid data is logged and the previous data stays in effect.
        /// </summary>
        public void ReloadData()
        {
            try
            {
                var data = GameDataFile.Read();
                _world.ReloadData(data);
                Data = data;
                CopySnapshot(_current);
                CopyDebugBoxes();
                DataReloaded?.Invoke();
                Debug.Log($"Reloaded {GameDataFile.FullPath}");
            }
            catch (Exception exception) when (exception is SimException || exception is System.IO.IOException)
            {
                Debug.LogError($"Data reload failed, keeping previous data: {exception.Message}");
            }
        }

        private void Step()
        {
            var buttons = InputOverride != null ? InputOverride() : GameInput.Held() | _latched;
            _latched = Buttons.None;

            _world.Step(new PlayerInput(buttons));
            Tick++;

            (_previous, _current) = (_current, _previous);
            CopySnapshot(_current);
            CopyDebugBoxes();

            if (EventRaised != null)
            {
                foreach (var simEvent in _world.DrainEvents())
                {
                    EventRaised(simEvent);
                }
            }
            else
            {
                _world.DrainEvents();
            }
        }

        private void CopyDebugBoxes()
        {
            _debugBoxes.Clear();
            if (!CollectDebugBoxes)
            {
                return;
            }

            foreach (var box in _world.ReadDebugBoxes())
            {
                _debugBoxes.Add(box);
            }
        }

        private void CopySnapshot(List<EntitySnapshot> target)
        {
            target.Clear();
            foreach (var snapshot in _world.ReadSnapshot())
            {
                target.Add(snapshot);
            }
        }
    }
}
