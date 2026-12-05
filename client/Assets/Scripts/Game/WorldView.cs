using System;
using System.Collections.Generic;
using System.Text;
using Relumine.Native;
using UnityEngine;

namespace Relumine.Game
{
    /// <summary>
    /// Draws the simulation with placeholder shapes: a floor for the room and
    /// a box with a shadow per entity, interpolated between the runner's two
    /// latest snapshots. Presentation only; nothing here feeds back into the
    /// simulation.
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

        private static readonly Color BackgroundColor = new Color(0.09f, 0.10f, 0.14f);
        private static readonly Color FloorColor = new Color(0.24f, 0.27f, 0.33f);
        private static readonly Color FloorLineColor = new Color(0.31f, 0.35f, 0.42f);
        private static readonly Color BodyColor = new Color(0.93f, 0.76f, 0.35f);
        private static readonly Color NoseColor = new Color(0.98f, 0.93f, 0.80f);
        private static readonly Color ShadowColor = new Color(0f, 0f, 0f, 0.45f);

        private SimRunner _runner;
        private Camera _camera;
        private Sprite _square;
        private Transform _floor;
        private Vector2 _roomSize;
        private readonly Dictionary<uint, EntityView> _views = new Dictionary<uint, EntityView>();
        private readonly List<uint> _stale = new List<uint>();

        private void Awake()
        {
            _runner = GetComponent<SimRunner>();
            _square = CreateSquareSprite();
            _runner.DataReloaded += BuildFloor;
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
            }
        }

        private void LateUpdate()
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
                    view = new EntityView(to.Id, _square, transform);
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

        private void AddQuad(Transform parent, string quadName, Vector2 bottomLeft, Vector2 size, Color color, int sortingOrder)
        {
            var quad = new GameObject(quadName).transform;
            quad.SetParent(parent, false);
            quad.localPosition = new Vector3(bottomLeft.x + size.x * 0.5f, bottomLeft.y, 0f);
            quad.localScale = new Vector3(size.x, size.y, 1f);
            var renderer = quad.gameObject.AddComponent<SpriteRenderer>();
            renderer.sprite = _square;
            renderer.color = color;
            renderer.sortingOrder = sortingOrder;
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

        private sealed class EntityView
        {
            private static readonly Vector2 BodySize = new Vector2(0.4f, 0.9f);
            private static readonly Vector2 NoseSize = new Vector2(0.14f, 0.14f);
            private static readonly Vector2 ShadowSize = new Vector2(0.56f, 0.12f);

            /// <summary>Interpolated position on the floor, ignoring height.</summary>
            public Vector2 GroundPosition { get; private set; }

            private readonly Transform _root;
            private readonly Transform _body;
            private readonly Transform _nose;
            private readonly Transform _shadow;
            private readonly SpriteRenderer _bodyRenderer;
            private readonly SpriteRenderer _noseRenderer;

            public EntityView(uint id, Sprite square, Transform parent)
            {
                _root = new GameObject($"Entity {id}").transform;
                _root.SetParent(parent, false);

                _shadow = AddPart("Shadow", square, ShadowSize, ShadowColor, out var shadowRenderer);
                shadowRenderer.sortingOrder = ShadowSortingOrder;
                _body = AddPart("Body", square, BodySize, BodyColor, out _bodyRenderer);
                _nose = AddPart("Nose", square, NoseSize, NoseColor, out _noseRenderer);
            }

            public void Apply(EntitySnapshot from, EntitySnapshot to, float alpha)
            {
                var x = Mathf.Lerp(Fixed.ToFloat(from.X), Fixed.ToFloat(to.X), alpha) / PixelsPerUnit;
                var y = Mathf.Lerp(Fixed.ToFloat(from.Y), Fixed.ToFloat(to.Y), alpha) / PixelsPerUnit;
                var z = Mathf.Lerp(Fixed.ToFloat(from.Z), Fixed.ToFloat(to.Z), alpha) / PixelsPerUnit;
                GroundPosition = new Vector2(x, y);

                // Height is drawn as extra screen-space Y; depth decides draw order.
                _root.localPosition = new Vector3(x, y, 0f);
                _shadow.localPosition = new Vector3(0f, -ShadowSize.y * 0.5f, 0f);
                _body.localPosition = new Vector3(0f, z, 0f);
                _nose.localPosition = new Vector3(to.Facing * BodySize.x * 0.5f, z + BodySize.y * 0.65f, 0f);

                var order = Mathf.Clamp(-Mathf.RoundToInt(y * PixelsPerUnit), ShadowSortingOrder + 1, short.MaxValue - 1);
                _bodyRenderer.sortingOrder = order;
                _noseRenderer.sortingOrder = order + 1;
            }

            public void Destroy()
            {
                UnityEngine.Object.Destroy(_root.gameObject);
            }

            private Transform AddPart(string partName, Sprite square, Vector2 size, Color color, out SpriteRenderer renderer)
            {
                var part = new GameObject(partName).transform;
                part.SetParent(_root, false);
                part.localScale = new Vector3(size.x, size.y, 1f);
                renderer = part.gameObject.AddComponent<SpriteRenderer>();
                renderer.sprite = square;
                renderer.color = color;
                return part;
            }
        }
    }
}
