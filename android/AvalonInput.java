package org.luzdeavalon.game;

import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import quad_native.QuadNative;

final class AvalonInput extends BaseInputConnection {
    AvalonInput(View view, EditorInfo attributes) {
        super(view, false);
        attributes.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
        attributes.imeOptions = EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_FULLSCREEN
            | EditorInfo.IME_FLAG_NO_EXTRACT_UI;
    }

    @Override
    public boolean commitText(CharSequence text, int cursorPosition) {
        for (int index = 0; index < text.length();) {
            int codePoint = Character.codePointAt(text, index);
            QuadNative.surfaceOnCharacter(codePoint);
            index += Character.charCount(codePoint);
        }
        return true;
    }

    @Override
    public boolean deleteSurroundingText(int before, int after) {
        for (int index = 0; index < before; index++) {
            key(KeyEvent.KEYCODE_DEL);
        }
        return true;
    }

    @Override
    public boolean deleteSurroundingTextInCodePoints(int before, int after) {
        return deleteSurroundingText(before, after);
    }

    @Override
    public boolean performEditorAction(int action) {
        key(KeyEvent.KEYCODE_ENTER);
        return true;
    }

    private static void key(int code) {
        QuadNative.surfaceOnKeyDown(code);
        QuadNative.surfaceOnKeyUp(code);
    }
}
