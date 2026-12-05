using System;
using System.Collections.Generic;
using System.Text;
using Relumine.Native;
using UnityEngine;

namespace Relumine.Game
{
    /// <summary>
    /// Draws the simulation with placeholder shapes: a floor for the room, a
    /// box with a shadow and a health bar per entity, hit sparks, and an
    /// optional overlay of the simulation's collision boxes. Entities are
    /// interpolated between the runner's two latest snapshots. Presentation
    /// only; nothing here feeds back into the simulation.
    /// </summary>
    [RequireComponent(typeof(SimRunner))]
    public sealed class WorldView : MonoBehaviour
    {
        /// <summary>Simulation units (pixels at the reference resolution) per Unity unit.</summary>
        public const float PixelsPerUnit = 100f;

        private const float CameraHalfHeight = 3.6f;
        private const float CameraHeightAboveFloorCentre = 1.2f;
        private const int FloorSortingOrder = -32000;
        private const int ShadowSortingOrder = -31000;
        private const int SparkSortingOrder = 31000;
        private const int DebugSortingOrder = 32000;
        private const float SparkSeconds = 0.12f;

        private static readonly Color BackgroundColor = new Color(0.09f, 0.10f, 0.14f);
        private static readonly Color FloorColor = new Color(0.24f, 0.27f, 0.33f);
        private static readonly Color FloorLineColor = new Color(0.31f, 0.35f, 0.42f);
        private static readonly Color NoseColor = new Color(0.98f, 0.93f, 0.80f);
        private static readonly Color ShadowColor = new Color(0f, 0f, 0f, 0.45f);
        private static readonly Color HitFlashColor = Color.white;
        private static readonly Color HealthBackColor = new Color(0f, 0f, 0f, 0.6f);
        private static readonly Color HealthFillColor = new Color(0.85f, 0.25f, 0.25f);
        private static readonly Color SparkColor = new Color(1f, 0.95f, 0.6f);
        private static readonly Color HurtBoxColor = new Color(0.2f, 0.9f, 0.4f, 0.22f);
        private static readonly Color HitBoxColor = new Color(1f, 0.2f, 0.2f, 0.55f);

        /// <summary>Whether the simulation's collision boxes are drawn. Toggled with F1.</summary>
        public bool ShowDebugBoxes = true;

        private SimRunner _runner;
        private Camera _camera;
        private Sprite _square;
        private Transform _floor;
        private Transform _overlay;
        private Vector2 _roomSize;
        private readonly Dictionary<uint, EntityView> _views = new Dictionary<uint, EntityView>();
        private readonly List<uint> _stale = new List<uint>();
        private readonly List<SpriteRenderer> _debugQuads = new List<SpriteRenderer>();
        private readonly List<Spark> _sparks = new List<Spark>();

        private void Awake()
        {
            _runner = GetComponent<SimRunner>();
            _square = CreateSquareSprite();
            _runner.DataReloaded += BuildFloor;
            _runner.EventRaised += OnSimEvent;

            _overlay = new GameObject("Overlay").transform;
            _overlay.SetParent(transform, false);
        }

        private void Start()
        {
            _camera = Camera.main;
            if (_camera == null)
            {
                _camera = new GameObject("Main Camera") { tag = "MainCamera" }.AddComponent<Camera>();
                _camera.transform.position = new Vector3(0f, 0f, -10f);
            }

            _camera.orthographic = true;
            _camera.orthographicSize = CameraHalfHeight;
            _camera.clearFlags = CameraClearFlags.SolidColor;
            _camera.backgroundColor = BackgroundColor;

            BuildFloor();
        }

        private void OnDestroy()
        {
            if (_runner != null)
            {
                _runner.DataReloaded -= BuildFloor;
                _runner.EventRaised -= OnSimEvent;
            }
        }

        private void LateUpdate()
        {
            if (GameInput.ToggleDebugBoxesPressed())
            {
                ShowDebugBoxes = !ShowDebugBoxes;
            }

            _runner.CollectDebugBoxes = ShowDebugBoxes;

            UpdateEntities();
            UpdateSparks();
            UpdateDebugBoxes();
        }

        private void UpdateEntities()
        {
            var current = _runner.Current;
            var previous = _runner.Previous;
            var alpha = _runner.Alpha;

            _stale.Clear();
            _stale.AddRange(_views.Keys);

            for (var i = 0; i < current.Count; i++)
            {
                var to = current[i];
                var from = FindById(previous, to.Id, to);
                if (!_views.TryGetValue(to.Id, out var view))
                {
                    view = new EntityView(to.Id, KindVisual.For(to.Kind), _square, transform);
                    _views.Add(to.Id, view);
                }

                _stale.Remove(to.Id);
                view.Apply(from, to, alpha);

                if (i == 0)
                {
                    FollowWithCamera(view.GroundPosition.x);
                }
            }

            foreach (var id in _stale)
            {
                _views[id].Destroy();
                _views.Remove(id);
            }
        }

        private static EntitySnapshot FindById(IReadOnlyList<EntitySnapshot> snapshots, uint id, EntitySnapshot fallback)
        {
            for (var i = 0; i < snapshots.Count; i++)
            {
                if (snapshots[i].Id == id)
                {
                    return snapshots[i];
                }
            }

            return fallback;
        }

        private void FollowWithCamera(float targetX)
        {
            var halfWidth = CameraHalfHeight * _camera.aspect;
            var x = _roomSize.x <= halfWidth * 2f
                ? _roomSize.x * 0.5f
                : Mathf.Clamp(targetX, halfWidth, _roomSize.x - halfWidth);
            var y = _roomSize.y * 0.5f + CameraHeightAboveFloorCentre;
            _camera.transform.position = new Vector3(x, y, _camera.transform.position.z);
        }

        private void OnSimEvent(SimEvent simEvent)
        {
            if (simEvent.Kind != (uint)SimEventKind.Hit)
            {
                return;
            }

            // Bigger hits (longer hitstop) get a bigger spark.
            var size = 0.18f + 0.03f * simEvent.Param;
            var position = ToScreen(simEvent.X, simEvent.Y, simEvent.Z);
            var renderer = AddQuad(_overlay, "Spark", position - new Vector2(size * 0.5f, size * 0.5f),
                new Vector2(size, size), SparkColor, SparkSortingOrder);
            renderer.transform.localRotation = Quaternion.Euler(0f, 0f, 45f);
            _sparks.Add(new Spark { Renderer = renderer, SecondsLeft = SparkSeconds });
        }

        private void UpdateSparks()
        {
            for (var i = _sparks.Count - 1; i >= 0; i--)
            {
                var spark = _sparks[i];
                spark.SecondsLeft -= Time.deltaTime;
                if (spark.SecondsLeft <= 0f)
                {
                    Destroy(spark.Renderer.gameObject);
                    _sparks.RemoveAt(i);
                    continue;
                }

                var color = SparkColor;
                color.a = spark.SecondsLeft / SparkSeconds;
                spark.Renderer.color = color;
                _sparks[i] = spark;
            }
        }

        /// <summary>
        /// Draws the boxes the simulation actually tests. They are as of the
        /// latest tick, not interpolated, so they can lead the drawn bodies by
        /// a fraction of a tick.
        /// </summary>
        private void UpdateDebugBoxes()
        {
            var boxes = _runner.DebugBoxes;
            var count = ShowDebugBoxes ? boxes.Count : 0;

            while (_debugQuads.Count < count)
            {
                _debugQuads.Add(AddQuad(_overlay, "Box", Vector2.zero, Vector2.one, Color.white, DebugSortingOrder));
            }

            for (var i = 0; i < _debugQuads.Count; i++)
            {
                var quad = _debugQuads[i];
                quad.enabled = i < count;
                if (i >= count)
                {
                    continue;
                }

                var box = boxes[i];
                var bottomLeft = ToScreen(box.XMin, box.Y, box.ZMin);
                var topRight = ToScreen(box.XMax, box.Y, box.ZMax);
                PlaceQuad(quad.transform, bottomLeft, topRight - bottomLeft);
                quad.color = box.Kind == (uint)DebugBoxKind.Hit ? HitBoxColor : HurtBoxColor;
            }
        }

        /// <summary>
        /// Simulation position to Unity position: height is drawn as extra
        /// screen-space Y on top of depth.
        /// </summary>
        private static Vector2 ToScreen(int rawX, int rawY, int rawZ)
        {
            return new Vector2(Fixed.ToFloat(rawX), Fixed.ToFloat(rawY) + Fixed.ToFloat(rawZ)) / PixelsPerUnit;
        }

        /// <summary>
        /// Rebuilds the floor from the room size in the data. The room size is
        /// read here only to draw a reference surface; the simulation applies
        /// the real bounds.
        /// </summary>
        private void BuildFloor()
        {
            if (_floor != null)
            {
                Destroy(_floor.gameObject);
            }

            var info = JsonUtility.FromJson<DataInfo>(Encoding.UTF8.GetString(_runner.Data));
            _roomSize = new Vector2(info.room.width, info.room.depth) / PixelsPerUnit;

            _floor = new GameObject("Floor").transform;
            _floor.SetParent(transform, false);
            AddQuad(_floor, "Surface", Vector2.zero, _roomSize, FloorColor, FloorSortingOrder);

            // A line every 100 simulation units makes movement readable.
            const float lineWidth = 0.02f;
            for (var x = 0f; x <= _roomSize.x + 0.001f; x += 1f)
            {
                AddQuad(_floor, "Line", new Vector2(x - lineWidth * 0.5f, 0f),
                    new Vector2(lineWidth, _roomSize.y), FloorLineColor, FloorSortingOrder + 1);
            }
        }

        private SpriteRenderer AddQuad(Transform parent, string quadName, Vector2 bottomLeft, Vector2 size, Color color, int sortingOrder)
        {
            var quad = new GameObject(quadName).transform;
            quad.SetParent(parent, false);
            PlaceQuad(quad, bottomLeft, size);
            var renderer = quad.gameObject.AddComponent<SpriteRenderer>();
            renderer.sprite = _square;
            renderer.color = color;
            renderer.sortingOrder = sortingOrder;
            return renderer;
        }

        // The square sprite's pivot is its bottom centre.
        private static void PlaceQuad(Transform quad, Vector2 bottomLeft, Vector2 size)
        {
            quad.localPosition = new Vector3(bottomLeft.x + size.x * 0.5f, bottomLeft.y, 0f);
            quad.localScale = new Vector3(size.x, size.y, 1f);
        }

        /// <summary>A one-unit white square with its pivot at the bottom centre.</summary>
        private static Sprite CreateSquareSprite()
        {
            var texture = new Texture2D(1, 1, TextureFormat.RGBA32, false)
            {
                name = "Placeholder",
                filterMode = FilterMode.Point,
            };
            texture.SetPixel(0, 0, Color.white);
            texture.Apply();
            return Sprite.Create(texture, new Rect(0f, 0f, 1f, 1f), new Vector2(0.5f, 0f), 1f);
        }

        [Serializable]
        private sealed class DataInfo
        {
            public RoomInfo room;
        }

        [Serializable]
        private sealed class RoomInfo
        {
            public int width;
            public int depth;
        }

        private struct Spark
        {
            public SpriteRenderer Renderer;
            public float SecondsLeft;
        }

        /// <summary>
        /// How a kind of entity looks. Keyed by the kind id from the data;
        /// this table is the client-side mapping from data ids to visuals and
        /// will point at real sprites once there are any.
        /// </summary>
        private readonly struct KindVisual
        {
            public readonly Vector2 Size;
            public readonly Color Color;

            private KindVisual(float widthPixels, float heightPixels, Color color)
            {
                Size = new Vector2(widthPixels, heightPixels) / PixelsPerUnit;
                Color = color;
            }

            public static KindVisual For(ushort kind)
            {
                switch (kind)
                {
                    case 1: return new KindVisual(36f, 88f, new Color(0.93f, 0.76f, 0.35f));
                    case 2: return new KindVisual(44f, 96f, new Color(0.55f, 0.62f, 0.72f));
                    default: return new KindVisual(40f, 90f, Color.magenta);
                }
            }
        }

        private sealed class EntityView
        {
            private static readonly Vector2 NoseSize = new Vector2(0.14f, 0.14f);
            private static readonly Vector2 ShadowSize = new Vector2(0.56f, 0.12f);
            private static readonly Vector2 HealthSize = new Vector2(0.6f, 0.06f);
            private const float HealthGap = 0.14f;
            private const float ShakeDistance = 0.03f;

            /// <summary>Interpolated position on the floor, ignoring height.</summary>
            public Vector2 GroundPosition { get; private set; }

            private readonly KindVisual _visual;
            private readonly Transform _root;
            private readonly Transform _body;
            private readonly Transform _nose;
            private readonly Transform _healthBack;
            private readonly Transform _healthFill;
            private readonly SpriteRenderer _bodyRenderer;
            private readonly SpriteRenderer _noseRenderer;
            private readonly SpriteRenderer _healthBackRenderer;
            private readonly SpriteRenderer _healthFillRenderer;

            public EntityView(uint id, KindVisual visual, Sprite square, Transform parent)
            {
                _visual = visual;
                _root = new GameObject($"Entity {id}").transform;
                _root.SetParent(parent, false);

                var shadow = AddPart(_root, "Shadow", square, ShadowSize, ShadowColor, out var shadowRenderer);
                shadow.localPosition = new Vector3(0f, -ShadowSize.y * 0.5f, 0f);
                shadowRenderer.sortingOrder = ShadowSortingOrder;

                _body = AddPart(_root, "Body", square, visual.Size, visual.Color, out _bodyRenderer);
                // The nose is a child of the body so that it tilts with it;
                // its size is given in the body's (non-uniform) local scale.
                _nose = AddPart(_body, "Nose", square,
                    new Vector2(NoseSize.x / visual.Size.x, NoseSize.y / visual.Size.y), NoseColor, out _noseRenderer);

                _healthBack = AddPart(_root, "Health Back", square, HealthSize, HealthBackColor, out _healthBackRenderer);
                _healthFill = AddPart(_root, "Health Fill", square, HealthSize, HealthFillColor, out _healthFillRenderer);
            }

            public void Apply(EntitySnapshot from, EntitySnapshot to, float alpha)
            {
                var x = Mathf.Lerp(Fixed.ToFloat(from.X), Fixed.ToFloat(to.X), alpha) / PixelsPerUnit;
                var y = Mathf.Lerp(Fixed.ToFloat(from.Y), Fixed.ToFloat(to.Y), alpha) / PixelsPerUnit;
                var z = Mathf.Lerp(Fixed.ToFloat(from.Z), Fixed.ToFloat(to.Z), alpha) / PixelsPerUnit;
                GroundPosition = new Vector2(x, y);

                var state = (SimState)to.State;
                var reeling = state == SimState.Hurt || state == SimState.Launched;
                var frozenByHit = reeling && to.Hitstop > 0;

                // Depth decides draw order; height is extra screen-space Y.
                _root.localPosition = new Vector3(x, y, 0f);
                var shake = frozenByHit ? (Time.frameCount % 2 == 0 ? ShakeDistance : -ShakeDistance) : 0f;
                var pose = Pose.For(state);
                var rotation = Quaternion.Euler(0f, 0f, pose.Degrees * to.Facing);
                // Rotate about a point on the body's centre line instead of
                // the sprite's own pivot at the feet.
                var pivot = new Vector3(0f, _visual.Size.y * pose.PivotHeight, 0f);
                var lowered = pose.Lying ? (_visual.Size.y - _visual.Size.x) * 0.5f : 0f;
                _body.localPosition = new Vector3(shake, z - lowered, 0f) + pivot - rotation * pivot;
                _body.localRotation = rotation;
                _nose.localPosition = new Vector3(to.Facing * 0.5f, 0.65f, 0f);
                _bodyRenderer.color = frozenByHit ? HitFlashColor : _visual.Color;

                var ratio = to.MaxHp > 0 ? Mathf.Clamp01((float)to.Hp / to.MaxHp) : 0f;
                var barY = z + _visual.Size.y + HealthGap;
                _healthBack.localPosition = new Vector3(0f, barY, 0f);
                _healthFill.localPosition = new Vector3(-HealthSize.x * (1f - ratio) * 0.5f, barY, 0f);
                _healthFill.localScale = new Vector3(HealthSize.x * ratio, HealthSize.y, 1f);

                var order = Mathf.Clamp(-Mathf.RoundToInt(y * PixelsPerUnit), ShadowSortingOrder + 1, short.MaxValue - 8);
                _bodyRenderer.sortingOrder = order;
                _noseRenderer.sortingOrder = order + 1;
                _healthBackRenderer.sortingOrder = order + 2;
                _healthFillRenderer.sortingOrder = order + 3;
            }

            /// <summary>
            /// How the placeholder body is posed in a state: a stand-in for
            /// hurt, launched and knocked-down sprites.
            /// </summary>
            private readonly struct Pose
            {
                /// <summary>Degrees the body leans back, before mirroring by facing.</summary>
                public readonly float Degrees;
                /// <summary>Height of the point it rotates about, as a fraction of body height.</summary>
                public readonly float PivotHeight;
                /// <summary>Whether to lower the body so that its long side rests on the floor.</summary>
                public readonly bool Lying;

                private Pose(float degrees, float pivotHeight, bool lying)
                {
                    Degrees = degrees;
                    PivotHeight = pivotHeight;
                    Lying = lying;
                }

                public static Pose For(SimState state)
                {
                    switch (state)
                    {
                        case SimState.Hurt: return new Pose(12f, 0f, false);
                        // Spinning about the middle keeps the body over its hurtbox.
                        case SimState.Launched: return new Pose(50f, 0.5f, false);
                        case SimState.Down: return new Pose(90f, 0.5f, true);
                        case SimState.GetUp: return new Pose(35f, 0f, false);
                        default: return new Pose(0f, 0f, false);
                    }
                }
            }

            public void Destroy()
            {
                UnityEngine.Object.Destroy(_root.gameObject);
            }

            private static Transform AddPart(Transform parent, string partName, Sprite square, Vector2 size, Color color, out SpriteRenderer renderer)
            {
                var part = new GameObject(partName).transform;
                part.SetParent(parent, false);
                part.localScale = new Vector3(size.x, size.y, 1f);
                renderer = part.gameObject.AddComponent<SpriteRenderer>();
                renderer.sprite = square;
                renderer.color = color;
                return part;
            }
        }
    }
}
