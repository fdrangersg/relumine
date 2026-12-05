using Relumine.Native;
using UnityEngine.InputSystem;

namespace Relumine.Game
{
    /// <summary>Maps keyboard and gamepad state to simulation buttons.</summary>
    internal static class GameInput
    {
        /// <summary>Buttons currently held down.</summary>
        public static Buttons Held()
        {
            var buttons = Buttons.None;

            var keyboard = Keyboard.current;
            if (keyboard != null)
            {
                if (keyboard.leftArrowKey.isPressed || keyboard.aKey.isPressed) buttons |= Buttons.Left;
                if (keyboard.rightArrowKey.isPressed || keyboard.dKey.isPressed) buttons |= Buttons.Right;
                if (keyboard.upArrowKey.isPressed || keyboard.wKey.isPressed) buttons |= Buttons.Up;
                if (keyboard.downArrowKey.isPressed || keyboard.sKey.isPressed) buttons |= Buttons.Down;
                if (keyboard.spaceKey.isPressed || keyboard.cKey.isPressed) buttons |= Buttons.Jump;
                if (keyboard.xKey.isPressed || keyboard.jKey.isPressed) buttons |= Buttons.Attack;
            }

            var gamepad = Gamepad.current;
            if (gamepad != null)
            {
                if (gamepad.dpad.left.isPressed || gamepad.leftStick.left.isPressed) buttons |= Buttons.Left;
                if (gamepad.dpad.right.isPressed || gamepad.leftStick.right.isPressed) buttons |= Buttons.Right;
                if (gamepad.dpad.up.isPressed || gamepad.leftStick.up.isPressed) buttons |= Buttons.Up;
                if (gamepad.dpad.down.isPressed || gamepad.leftStick.down.isPressed) buttons |= Buttons.Down;
                if (gamepad.buttonSouth.isPressed) buttons |= Buttons.Jump;
                if (gamepad.buttonWest.isPressed) buttons |= Buttons.Attack;
            }

            return buttons;
        }

        /// <summary>
        /// Action buttons that went down during this rendered frame. A tap can
        /// begin and end between two simulation ticks, so the runner latches
        /// these until the next tick instead of relying on <see cref="Held"/>.
        /// </summary>
        public static Buttons PressedThisFrame()
        {
            var buttons = Buttons.None;

            var keyboard = Keyboard.current;
            if (keyboard != null)
            {
                if (keyboard.spaceKey.wasPressedThisFrame || keyboard.cKey.wasPressedThisFrame) buttons |= Buttons.Jump;
                if (keyboard.xKey.wasPressedThisFrame || keyboard.jKey.wasPressedThisFrame) buttons |= Buttons.Attack;
            }

            var gamepad = Gamepad.current;
            if (gamepad != null)
            {
                if (gamepad.buttonSouth.wasPressedThisFrame) buttons |= Buttons.Jump;
                if (gamepad.buttonWest.wasPressedThisFrame) buttons |= Buttons.Attack;
            }

            return buttons;
        }

        public static bool ToggleDebugBoxesPressed()
        {
            var keyboard = Keyboard.current;
            return keyboard != null && keyboard.f1Key.wasPressedThisFrame;
        }

        public static bool ReloadDataPressed()
        {
            var keyboard = Keyboard.current;
            return keyboard != null && keyboard.f5Key.wasPressedThisFrame;
        }
    }
}
