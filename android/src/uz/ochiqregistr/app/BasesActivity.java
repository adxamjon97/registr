package uz.ochiqregistr.app;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.content.Intent;
import android.os.Bundle;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;
import java.util.List;

/** The first screen: bases of this phone and a way to add one. With a known base the program opens it at once. */
public final class BasesActivity extends Activity {
    /** The person has come back from a window and wants to see the list. */
    static final String LIST = "list";
    private static final int SCAN = 1;
    private Bases bases;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        bases = new Bases(this);
        List<String> all = bases.all();
        if (state == null && !all.isEmpty() && !getIntent().getBooleanExtra(LIST, false)) { open(all.get(0)); }
        draw();
    }
    @Override protected void onNewIntent(Intent intent) { super.onNewIntent(intent); setIntent(intent); draw(); }
    @Override protected void onResume() { super.onResume(); draw(); }

    private void draw() {
        LinearLayout column = Look.column(this);
        final List<String> all = bases.all();
        TextView title = Look.text(this, getString(all.isEmpty() ? R.string.add : R.string.bases), 26, R.color.text);
        column.addView(title);
        for (final String address : all) {
            TextView row = Look.text(this, Bases.name(address), 17, R.color.text);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setMinHeight(Look.points(this, 60));
            row.setPadding(Look.points(this, 16), 0, Look.points(this, 16), 0);
            row.setBackground(Look.ground(this, 0, true));
            row.setOnClickListener(new View.OnClickListener() { @Override public void onClick(View view) { open(address); } });
            row.setOnLongClickListener(new View.OnLongClickListener() { @Override public boolean onLongClick(View view) { askToRemove(address); return true; } });
            column.addView(row, Look.wide(this, 12));
        }
        if (all.isEmpty()) { column.addView(Look.text(this, getString(R.string.how), 16, R.color.muted), Look.wide(this, 8)); }
        column.addView(Look.button(this, R.string.scan, all.isEmpty(), new View.OnClickListener() {
            @Override public void onClick(View view) { startActivityForResult(new Intent(BasesActivity.this, ScanActivity.class), SCAN); }
        }), Look.wide(this, 28));
        column.addView(Look.button(this, R.string.type, false, new View.OnClickListener() { @Override public void onClick(View view) { askAddress(); } }), Look.wide(this, 12));
        ScrollView scroll = new ScrollView(this);
        scroll.addView(column);
        Look.show(this, scroll);
    }
    private void open(String address) {
        bases.first(address);
        startActivity(new Intent(this, WindowActivity.class).putExtra(WindowActivity.ADDRESS, address));
    }

    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request != SCAN || data == null) { return; }
        if (data.getBooleanExtra(ScanActivity.NO_CAMERA, false)) { Toast.makeText(this, R.string.no_camera, Toast.LENGTH_LONG).show(); askAddress(); return; }
        take(data.getStringExtra(ScanActivity.TEXT));
    }
    private void askAddress() {
        final EditText field = new EditText(this);
        field.setHint(R.string.address);
        field.setSingleLine(true);
        field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        field.setImeOptions(EditorInfo.IME_ACTION_DONE);
        FrameLayout room = new FrameLayout(this);
        int edge = Look.points(this, 20);
        room.setPadding(edge, edge / 2, edge, 0);
        room.addView(field);
        new AlertDialog.Builder(this).setTitle(R.string.type).setView(room).setNegativeButton(R.string.cancel, null)
            .setPositiveButton(R.string.keep, new DialogInterface.OnClickListener() { @Override public void onClick(DialogInterface dialog, int which) { take(field.getText().toString()); } })
            .show();
        field.requestFocus();
    }
    private void take(String text) {
        final String address = text == null ? null : Bases.address(text);
        if (address == null) { Toast.makeText(this, R.string.bad_address, Toast.LENGTH_LONG).show(); return; }
        if (!Bases.isOpen(address)) { open(address); return; }
        new AlertDialog.Builder(this).setTitle(R.string.open_title).setMessage(R.string.open_text).setNegativeButton(R.string.cancel, null)
            .setPositiveButton(R.string.open_keep, new DialogInterface.OnClickListener() { @Override public void onClick(DialogInterface dialog, int which) { open(address); } })
            .show();
    }
    private void askToRemove(final String address) {
        new AlertDialog.Builder(this).setTitle(getString(R.string.remove, Bases.name(address))).setMessage(R.string.remove_text).setNegativeButton(R.string.cancel, null)
            .setPositiveButton(R.string.remove_yes, new DialogInterface.OnClickListener() { @Override public void onClick(DialogInterface dialog, int which) { bases.remove(address); draw(); } })
            .show();
    }
}
