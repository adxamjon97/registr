package uz.ochiqregistr.app;

import android.app.Activity;
import android.content.Context;
import android.content.res.Configuration;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.content.res.ColorStateList;
import android.os.Build;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.widget.LinearLayout;
import android.widget.TextView;

/** The same few things as in the window of the program: one edge, one main button, thin lines. */
final class Look {
    private Look() {}

    static int points(Context context, int size) { return Math.round(size * context.getResources().getDisplayMetrics().density); }
    static boolean isDark(Context context) {
        return (context.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
    }
    static LinearLayout column(Context context) {
        LinearLayout column = new LinearLayout(context);
        column.setOrientation(LinearLayout.VERTICAL);
        int edge = points(context, 20);
        column.setPadding(edge, edge, edge, edge);
        return column;
    }
    static TextView text(Context context, CharSequence words, int size, int colour) {
        TextView view = new TextView(context);
        view.setText(words);
        view.setTextSize(size);
        view.setTextColor(context.getColor(colour));
        return view;
    }
    static TextView button(Context context, int words, boolean isMain, View.OnClickListener press) {
        TextView button = text(context, context.getString(words), 16, isMain ? android.R.color.white : R.color.main);
        button.setGravity(Gravity.CENTER);
        button.setMinHeight(points(context, 52));
        button.setBackground(ground(context, isMain ? context.getColor(R.color.main) : 0, !isMain));
        button.setOnClickListener(press);
        return button;
    }
    static RippleDrawable ground(Context context, int colour, boolean hasLine) {
        GradientDrawable shape = new GradientDrawable();
        shape.setCornerRadius(points(context, 10));
        shape.setColor(colour);
        if (hasLine) { shape.setStroke(points(context, 1), context.getColor(R.color.line)); }
        GradientDrawable mask = new GradientDrawable();
        mask.setCornerRadius(points(context, 10));
        mask.setColor(0xff000000);
        return new RippleDrawable(ColorStateList.valueOf(0x22808080), shape, mask);
    }
    static LinearLayout.LayoutParams wide(Context context, int above) {
        LinearLayout.LayoutParams place = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        place.topMargin = points(context, above);
        return place;
    }
    /** Newer systems draw a program under their bars and the keyboard: its content keeps away from them. */
    static void keepAway(View content) {
        content.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override public WindowInsets onApplyWindowInsets(View view, WindowInsets insets) {
                view.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(), insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
                return insets.consumeSystemWindowInsets();
            }
        });
    }
    static void show(Activity activity, View content) {
        activity.setContentView(content);
        keepAway(content);
    }
}
