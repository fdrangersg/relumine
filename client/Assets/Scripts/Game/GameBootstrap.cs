using UnityEngine;

namespace Relumine.Game
{
    /// <summary>
    /// Creates the simulation runner and its view when play starts, so scenes
    /// do not need to be wired by hand while the client is still a prototype.
    /// </summary>
    internal static class GameBootstrap
    {
        public const string RootName = "Sim";

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        private static void Start()
        {
            var root = new GameObject(RootName);
            root.AddComponent<SimRunner>();
            root.AddComponent<WorldView>();
        }
    }
}
