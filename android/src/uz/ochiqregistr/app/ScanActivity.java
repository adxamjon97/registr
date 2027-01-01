package uz.ochiqregistr.app;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.hardware.Camera;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.view.Gravity;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.TextView;
import com.google.zxing.BarcodeFormat;
import com.google.zxing.BinaryBitmap;
import com.google.zxing.DecodeHintType;
import com.google.zxing.MultiFormatReader;
import com.google.zxing.NotFoundException;
import com.google.zxing.PlanarYUVLuminanceSource;
import com.google.zxing.common.HybridBinarizer;
import java.util.Collections;
import java.util.EnumMap;
import java.util.List;
import java.util.Map;

/** The camera reads a QR code. The old interface of the camera is enough for it and works on every phone the same. */
@SuppressWarnings("deprecation")
public final class ScanActivity extends Activity implements SurfaceHolder.Callback, Camera.PreviewCallback {
    static final String TEXT = "text";
    static final String NO_CAMERA = "no_camera";
    private final MultiFormatReader reader = new MultiFormatReader();
    private final Handler screen = new Handler(Looper.getMainLooper());
    private HandlerThread thread;
    private Handler work;
    private Camera camera;
    private SurfaceView view;
    private boolean isFound;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        Map<DecodeHintType, Object> hints = new EnumMap<>(DecodeHintType.class);
        hints.put(DecodeHintType.POSSIBLE_FORMATS, Collections.singletonList(BarcodeFormat.QR_CODE));
        reader.setHints(hints);
        view = new SurfaceView(this);
        view.getHolder().addCallback(this);
        FrameLayout room = new FrameLayout(this);
        room.setBackgroundColor(0xff000000);
        room.addView(view, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT, Gravity.CENTER));
        TextView words = Look.text(this, getString(R.string.aim), 17, android.R.color.white);
        words.setGravity(Gravity.CENTER);
        words.setBackgroundColor(0x99000000);
        words.setMinHeight(Look.points(this, 72));
        room.addView(words, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM));
        Look.show(this, room);
        if (!isAllowed()) { requestPermissions(new String[] { Manifest.permission.CAMERA }, 1); }
    }
    private boolean isAllowed() { return checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED; }
    @Override public void onRequestPermissionsResult(int request, String[] names, int[] answers) {
        // an empty answer: the question was interrupted
        if (answers.length == 0) { finish(); return; }
        if (isAllowed()) { begin(view.getHolder()); } else { giveUp(); }
    }
    private void giveUp() { setResult(RESULT_OK, new Intent().putExtra(NO_CAMERA, true)); finish(); }

    @Override public void surfaceCreated(SurfaceHolder holder) { if (isAllowed()) { begin(holder); } }
    @Override public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {}
    @Override public void surfaceDestroyed(SurfaceHolder holder) { end(); }

    private void begin(SurfaceHolder holder) {
        if (camera != null || !holder.getSurface().isValid()) { return; }
        try {
            int back = back();
            camera = Camera.open(back);
            Camera.Parameters settings = camera.getParameters();
            List<String> focus = settings.getSupportedFocusModes();
            if (focus != null && focus.contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE)) { settings.setFocusMode(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE); }
            Camera.Size size = near(settings.getSupportedPreviewSizes());
            settings.setPreviewSize(size.width, size.height);
            camera.setParameters(settings);
            int turn = turn(back);
            camera.setDisplayOrientation(turn);
            fit(turn % 180 == 0 ? size.width : size.height, turn % 180 == 0 ? size.height : size.width);
            camera.setPreviewDisplay(holder);
            camera.startPreview();
        } catch (Exception error) { end(); giveUp(); return; }
        thread = new HandlerThread("scan");
        thread.start();
        work = new Handler(thread.getLooper());
        camera.setOneShotPreviewCallback(this);
    }
    private void end() {
        if (camera != null) { camera.setOneShotPreviewCallback(null); camera.release(); camera = null; }
        if (thread != null) { thread.quit(); thread = null; }
    }
    private static int back() {
        Camera.CameraInfo info = new Camera.CameraInfo();
        for (int at = 0; at < Camera.getNumberOfCameras(); at++) { Camera.getCameraInfo(at, info); if (info.facing == Camera.CameraInfo.CAMERA_FACING_BACK) { return at; } }
        return 0;
    }
    private int turn(int number) {
        Camera.CameraInfo info = new Camera.CameraInfo();
        Camera.getCameraInfo(number, info);
        int window = getWindowManager().getDefaultDisplay().getRotation() * 90;
        return info.facing == Camera.CameraInfo.CAMERA_FACING_FRONT ? (720 - info.orientation - window) % 360 : (info.orientation - window + 360) % 360;
    }
    /** About a million points is enough for a code and is read quickly. */
    private static Camera.Size near(List<Camera.Size> sizes) {
        Camera.Size best = sizes.get(0);
        for (Camera.Size size : sizes) { if (Math.abs(size.width * size.height - 1000000) < Math.abs(best.width * best.height - 1000000)) { best = size; } }
        return best;
    }
    /** The picture keeps its shape and covers the screen. */
    private void fit(final int width, final int height) {
        view.post(new Runnable() {
            @Override public void run() {
                ViewGroup room = (ViewGroup) view.getParent();
                float scale = Math.max(room.getWidth() / (float) width, room.getHeight() / (float) height);
                view.setLayoutParams(new FrameLayout.LayoutParams(Math.round(width * scale), Math.round(height * scale), Gravity.CENTER));
            }
        });
    }

    @Override public void onPreviewFrame(final byte[] picture, Camera from) {
        final Camera.Size size = from.getParameters().getPreviewSize();
        work.post(new Runnable() {
            @Override public void run() {
                final String text = read(picture, size.width, size.height);
                screen.post(new Runnable() { @Override public void run() { heard(text); } });
            }
        });
    }
    private String read(byte[] picture, int width, int height) {
        try { return reader.decodeWithState(new BinaryBitmap(new HybridBinarizer(new PlanarYUVLuminanceSource(picture, width, height, 0, 0, width, height, false)))).getText(); }
        catch (NotFoundException error) { return null; }
        finally { reader.reset(); }
    }
    private void heard(String text) {
        if (isFound || camera == null) { return; }
        if (text == null) { camera.setOneShotPreviewCallback(this); return; }
        isFound = true;
        setResult(RESULT_OK, new Intent().putExtra(TEXT, text));
        finish();
    }
}
