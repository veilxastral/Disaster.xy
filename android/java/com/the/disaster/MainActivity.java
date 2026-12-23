package com.the.disaster;

import android.app.Dialog;
import android.app.NativeActivity;
import android.content.DialogInterface;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.os.Bundle;
import android.text.InputFilter;
import android.text.InputType;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.Window;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

public class MainActivity extends NativeActivity {
    private final Object imeLock = new Object();
    /** "1" + text when confirmed, "0" when cancelled, null while the dialog is open. */
    private String imeResult = null;
    private boolean imeOpen = false;

    /** Called from the game thread: opens a dialog that uses the phone's own keyboard. */
    public void showTextInput(final String title, final String initial, final int maxLen,
                              final boolean password, final String okLabel,
                              final String cancelLabel) {
        synchronized (imeLock) {
            imeResult = null;
            imeOpen = true;
        }
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    openTextDialog(title, initial, maxLen, password, okLabel, cancelLabel);
                } catch (RuntimeException e) {
                    finishTextInput("0");
                }
            }
        });
    }

    /** Called from the game thread every frame while the dialog is open. */
    public String pollTextInput() {
        synchronized (imeLock) {
            if (imeOpen) {
                return null;
            }
            String r = imeResult;
            imeResult = null;
            return r == null ? "0" : r;
        }
    }

    private void finishTextInput(String result) {
        synchronized (imeLock) {
            if (!imeOpen) {
                return;
            }
            imeResult = result;
            imeOpen = false;
        }
    }

    private int dp(float v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    /** A rounded box in the game's dark crimson look. */
    private GradientDrawable box(int fill, int stroke, float radius, float strokeDp) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(fill);
        d.setCornerRadius(dp(radius));
        d.setStroke(Math.max(1, dp(strokeDp)), stroke);
        return d;
    }

    private TextView button(String label, int fill, int stroke) {
        TextView b = new TextView(this);
        b.setText(label);
        b.setTextColor(Color.WHITE);
        b.setTextSize(TypedValue.COMPLEX_UNIT_SP, 16);
        b.setTypeface(Typeface.create("sans-serif-condensed", Typeface.BOLD));
        b.setGravity(Gravity.CENTER);
        b.setAllCaps(false);
        b.setPadding(dp(12), dp(10), dp(12), dp(10));
        b.setBackground(box(fill, stroke, 8, 1.5f));
        b.setClickable(true);
        return b;
    }

    private void openTextDialog(String title, String initial, int maxLen, boolean password,
                                String okLabel, String cancelLabel) {
        final Dialog dialog = new Dialog(this);
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(dp(20), dp(16), dp(20), dp(16));
        root.setBackground(box(0xF2160609, 0xFFC32A3E, 12, 2));

        TextView head = new TextView(this);
        head.setText(title);
        head.setTextColor(Color.WHITE);
        head.setTextSize(TypedValue.COMPLEX_UNIT_SP, 19);
        head.setTypeface(Typeface.create("sans-serif-condensed", Typeface.BOLD));
        head.setGravity(Gravity.CENTER);
        root.addView(head, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));

        View line = new View(this);
        line.setBackgroundColor(0xFFE1304A);
        LinearLayout.LayoutParams lineLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, Math.max(1, dp(1.5f)));
        lineLp.setMargins(0, dp(10), 0, dp(14));
        root.addView(line, lineLp);

        final EditText input = new EditText(this);
        input.setSingleLine(true);
        input.setTextColor(Color.WHITE);
        input.setHintTextColor(0xFFAF828C);
        input.setTextSize(TypedValue.COMPLEX_UNIT_SP, 18);
        input.setGravity(Gravity.CENTER);
        input.setPadding(dp(12), dp(10), dp(12), dp(10));
        input.setBackground(box(0xFF0C0407, 0xFF5FE4FF, 8, 1.5f));
        if (maxLen > 0) {
            input.setFilters(new InputFilter[] { new InputFilter.LengthFilter(maxLen) });
        }
        if (password) {
            input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        } else {
            input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        }
        input.setImeOptions(EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI
                | EditorInfo.IME_FLAG_NO_FULLSCREEN);
        if (initial != null) {
            input.setText(initial);
            // Whole text selected: typing replaces it, a tap puts the cursor anywhere.
            input.setSelectAllOnFocus(true);
            input.selectAll();
        }
        root.addView(input, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));

        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams rowLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        rowLp.setMargins(0, dp(16), 0, 0);
        TextView cancel = button(cancelLabel == null ? "Cancel" : cancelLabel, 0xFF4E101A, 0xFFDC3848);
        TextView ok = button(okLabel == null ? "OK" : okLabel, 0xFFB01E32, 0xFFFF5C6C);
        LinearLayout.LayoutParams half = new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        LinearLayout.LayoutParams half2 = new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        half2.setMargins(dp(12), 0, 0, 0);
        row.addView(cancel, half);
        row.addView(ok, half2);
        root.addView(row, rowLp);

        dialog.setContentView(root);
        dialog.setCanceledOnTouchOutside(true);

        cancel.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                finishTextInput("0");
                dialog.dismiss();
            }
        });
        ok.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                finishTextInput("1" + input.getText().toString());
                dialog.dismiss();
            }
        });
        dialog.setOnCancelListener(new DialogInterface.OnCancelListener() {
            @Override
            public void onCancel(DialogInterface d) {
                finishTextInput("0");
            }
        });
        dialog.setOnDismissListener(new DialogInterface.OnDismissListener() {
            @Override
            public void onDismiss(DialogInterface d) {
                finishTextInput("0");
                hideSystemBars();
            }
        });
        input.setOnEditorActionListener(new TextView.OnEditorActionListener() {
            @Override
            public boolean onEditorAction(TextView v, int actionId, KeyEvent event) {
                boolean enter = event != null && event.getKeyCode() == KeyEvent.KEYCODE_ENTER
                        && event.getAction() == KeyEvent.ACTION_DOWN;
                if (actionId == EditorInfo.IME_ACTION_DONE || enter) {
                    finishTextInput("1" + input.getText().toString());
                    dialog.dismiss();
                    return true;
                }
                return false;
            }
        });

        Window w = dialog.getWindow();
        if (w != null) {
            w.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
            w.setDimAmount(0.72f);
            w.addFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND
                    | WindowManager.LayoutParams.FLAG_FULLSCREEN);
            w.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE
                    | WindowManager.LayoutParams.SOFT_INPUT_ADJUST_PAN);
            int screenW = getResources().getDisplayMetrics().widthPixels;
            w.setLayout(Math.min(dp(420), (int) (screenW * 0.86f)),
                    WindowManager.LayoutParams.WRAP_CONTENT);
            w.setGravity(Gravity.CENTER_HORIZONTAL | Gravity.TOP);
            WindowManager.LayoutParams lp = w.getAttributes();
            lp.y = dp(24);
            w.setAttributes(lp);
        }
        dialog.show();
        input.requestFocus();
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        if (Build.VERSION.SDK_INT >= 28) {
            WindowManager.LayoutParams lp = getWindow().getAttributes();
            lp.layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            getWindow().setAttributes(lp);
        }
        hideSystemBars();
    }

    @Override
    protected void onResume() {
        super.onResume();
        hideSystemBars();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            hideSystemBars();
        }
    }

    @SuppressWarnings("deprecation")
    private void hideSystemBars() {
        View decor = getWindow().getDecorView();
        if (decor == null) {
            return;
        }
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            WindowInsetsController controller = getWindow().getInsetsController();
            if (controller != null) {
                controller.hide(WindowInsets.Type.statusBars() | WindowInsets.Type.navigationBars());
                controller.setSystemBarsBehavior(
                        WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            decor.setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                            | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_FULLSCREEN);
        }
    }
}
