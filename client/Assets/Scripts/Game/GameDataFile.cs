using System.IO;
using UnityEngine;

namespace Relumine.Game
{
    /// <summary>
    /// Locates the data tables. For now they are read straight from the
    /// repository's data/ directory, which only works in the editor; shipping
    /// them with a player build is not set up yet.
    /// </summary>
    public static class GameDataFile
    {
        public static string FullPath =>
            Path.GetFullPath(Path.Combine(Application.dataPath, "..", "..", "data", "game.json"));

        public static byte[] Read()
        {
            return File.ReadAllBytes(FullPath);
        }
    }
}
