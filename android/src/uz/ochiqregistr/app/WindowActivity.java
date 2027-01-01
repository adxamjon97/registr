package uz.ochiqregistr.app;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.net.http.SslError;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.ParcelFileDescriptor;
import android.print.PageRange;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintDocumentInfo;
import android.print.PrintManager;
import android.util.Base64;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.JavascriptInterface;
import android.webkit.SslErrorHandler;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.Toast;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStream;

/** The window of a base: the page of its server, and nothing of any other site. */
public final class WindowActivity extends Activity {
    static final String ADDRESS = "address";
    private static final int PICK = 1;
    private static final int SAVE = 2;
    private String address;
    private WebView page;
    private FrameLayout room;
    private boolean isBroken;
    private ValueCallback<Uri[]> picked;
    private byte[] file;

    @SuppressLint({ "SetJavaScriptEnabled", "AddJavascriptInterface" })
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        address = getIntent().getStringExtra(ADDRESS);
        room = new FrameLayout(this);
        page = new WebView(this);
        page.setBackgroundColor(getColor(R.color.ground));
        WebSettings settings = page.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setTextZoom(100);
        page.addJavascriptInterface(new Device(), "RegistrDevice");
        page.setWebViewClient(new Client());
        page.setWebChromeClient(new Chooser());
        room.addView(page, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        Look.show(this, room);
        // the name of the window lives in the page: a phone that has closed the program to save memory comes back to the same one
        if (state == null || page.restoreState(state) == null) { page.loadUrl(address + "/"); }
    }
    @Override protected void onSaveInstanceState(Bundle state) { super.onSaveInstanceState(state); page.saveState(state); }
    @Override protected void onPause() { super.onPause(); page.onPause(); }
    @Override protected void onResume() { super.onResume(); page.onResume(); }
    @Override protected void onDestroy() { room.removeAllViews(); page.destroy(); super.onDestroy(); }

    private boolean isOurs(Uri uri) { return uri != null && uri.getScheme() != null && uri.getEncodedAuthority() != null && address.equalsIgnoreCase(uri.getScheme() + "://" + uri.getEncodedAuthority()); }
    private void toBases() { startActivity(new Intent(this, BasesActivity.class).putExtra(BasesActivity.LIST, true).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP)); finish(); }

    /** Back is Esc of the window; where nothing waits for it, the window itself asks nothing and the list of bases is one more press away. */
    @Override public void onBackPressed() {
        if (isBroken) { toBases(); return; }
        page.evaluateJavascript("window.registrBack ? window.registrBack() : true", new ValueCallback<String>() {
            @Override public void onReceiveValue(String isLast) { if ("true".equals(isLast)) { toBases(); } }
        });
    }

    private void broken(int title, int text) {
        if (isBroken) { return; }
        isBroken = true;
        page.setVisibility(View.GONE);
        final LinearLayout column = Look.column(this);
        column.addView(Look.text(this, getString(title), 24, R.color.text));
        column.addView(Look.text(this, getString(text), 16, R.color.muted), Look.wide(this, 8));
        column.addView(Look.button(this, R.string.again, true, new View.OnClickListener() {
            @Override public void onClick(View view) { isBroken = false; room.removeView(column); page.setVisibility(View.VISIBLE); page.loadUrl(address + "/"); }
        }), Look.wide(this, 28));
        column.addView(Look.button(this, R.string.to_bases, false, new View.OnClickListener() { @Override public void onClick(View view) { toBases(); } }), Look.wide(this, 12));
        room.addView(column);
    }

    private final class Client extends WebViewClient {
        /** Another site opens in the browser of the phone, never here: it would hear what the page may ask of the phone. */
        @SuppressWarnings("deprecation")
        @Override public boolean shouldOverrideUrlLoading(WebView view, String link) {
            Uri uri = Uri.parse(link);
            if (isOurs(uri)) { return false; }
            if ("https".equals(uri.getScheme()) || "http".equals(uri.getScheme())) { try { startActivity(new Intent(Intent.ACTION_VIEW, uri)); } catch (RuntimeException error) { /* there is no browser */ } }
            return true;
        }
        @Override public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) { if (request.isForMainFrame()) { broken(R.string.lost, R.string.lost_text); } }
        @Override public void onReceivedHttpError(WebView view, WebResourceRequest request, WebResourceResponse answer) { if (request.isForMainFrame()) { broken(R.string.lost, R.string.lost_text); } }
        @Override public void onReceivedSslError(WebView view, SslErrorHandler handler, SslError error) { handler.cancel(); broken(R.string.bad_seal, R.string.bad_seal_text); }
    }
    private final class Chooser extends WebChromeClient {
        @Override public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> answer, FileChooserParams wanted) {
            if (picked != null) { picked.onReceiveValue(null); }
            picked = answer;
            try { startActivityForResult(wanted.createIntent(), PICK); } catch (RuntimeException error) { picked = null; return false; }
            return true;
        }
    }
    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == PICK && picked != null) { picked.onReceiveValue(WebChromeClient.FileChooserParams.parseResult(result, data)); picked = null; }
        if (request == SAVE && file != null) {
            if (result == RESULT_OK && data != null && data.getData() != null) { save(data.getData()); }
            file = null;
        }
    }
    private void save(Uri place) {
        try (OutputStream out = getContentResolver().openOutputStream(place)) { if (out == null) { throw new IOException(); } out.write(file); }
        catch (IOException | RuntimeException error) { Toast.makeText(this, R.string.not_kept, Toast.LENGTH_LONG).show(); }
    }

    /** What the page of the server may ask of the phone. */
    private final class Device {
        @JavascriptInterface public void give(final String name, String body, final boolean isPrinted) {
            final byte[] bytes = Base64.decode(body, Base64.DEFAULT);
            runOnUiThread(new Runnable() { @Override public void run() { if (isPrinted) { print(name, bytes); } else { ask(name, bytes); } } });
        }
    }
    private void ask(String name, byte[] bytes) {
        file = bytes;
        String kind = android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substring(name.lastIndexOf('.') + 1).toLowerCase(java.util.Locale.ROOT));
        Intent wanted = new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType(kind == null ? "application/octet-stream" : kind).putExtra(Intent.EXTRA_TITLE, name);
        try { startActivityForResult(wanted, SAVE); } catch (RuntimeException error) { file = null; Toast.makeText(this, R.string.not_kept, Toast.LENGTH_LONG).show(); }
    }
    private void print(final String name, final byte[] bytes) {
        PrintManager manager = (PrintManager) getSystemService(Context.PRINT_SERVICE);
        if (manager == null) { ask(name, bytes); return; }
        manager.print(name, new PrintDocumentAdapter() {
            @Override public void onLayout(PrintAttributes was, PrintAttributes now, CancellationSignal signal, LayoutResultCallback answer, Bundle extra) {
                answer.onLayoutFinished(new PrintDocumentInfo.Builder(name).setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).build(), false);
            }
            @Override public void onWrite(PageRange[] pages, ParcelFileDescriptor place, CancellationSignal signal, WriteResultCallback answer) {
                try (OutputStream out = new FileOutputStream(place.getFileDescriptor())) { out.write(bytes); } catch (IOException error) { answer.onWriteFailed(error.getMessage()); return; }
                answer.onWriteFinished(new PageRange[] { PageRange.ALL_PAGES });
            }
        }, null);
    }
}
