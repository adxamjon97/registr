package uz.ochiqregistr.app;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Scanner;

/** Addresses of servers that this phone knows, the last opened one first. */
final class Bases {
    private static final String LIST = "list";
    private static final String OWN = "own";
    private final SharedPreferences kept;

    Bases(Context context) {
        kept = context.getSharedPreferences("bases", Context.MODE_PRIVATE);
        String own = own(context);
        // the address of a program of one's own comes once: who removes it does not get it back before the address is another
        if (own != null && !own.equals(kept.getString(OWN, null))) { first(own); kept.edit().putString(OWN, own).apply(); }
    }
    /** The address that Registr Studio has put into the program; `null` in the common one. */
    private static String own(Context context) {
        try (Scanner text = new Scanner(context.getAssets().open("server"), "UTF-8")) { return text.hasNextLine() ? address(text.nextLine()) : null; }
        catch (IOException none) { return null; }
    }

    List<String> all() {
        List<String> found = new ArrayList<>();
        for (String line : kept.getString(LIST, "").split("\n")) { if (!line.isEmpty()) { found.add(line); } }
        return found;
    }
    void first(String address) {
        List<String> all = all();
        all.remove(address);
        all.add(0, address);
        write(all);
    }
    void remove(String address) {
        List<String> all = all();
        all.remove(address);
        write(all);
    }
    private void write(List<String> all) {
        StringBuilder text = new StringBuilder();
        for (String line : all) { text.append(line).append('\n'); }
        kept.edit().putString(LIST, text.toString()).apply();
    }

    /** An address as it is kept: `https://name[:port]`. `null`: this is no address. Who writes only a name means HTTPS. */
    static String address(String text) {
        String whole = text.trim();
        if (!whole.contains("://")) { whole = "https://" + whole; }
        Uri uri = Uri.parse(whole);
        String scheme = uri.getScheme() == null ? "" : uri.getScheme().toLowerCase(Locale.ROOT);
        String host = uri.getHost();
        boolean isKnown = scheme.equals("https") || scheme.equals("http");
        // a name before `@` would let one address look like another
        if (!isKnown || host == null || host.isEmpty() || host.contains(" ") || uri.getUserInfo() != null) { return null; }
        String shown = host.contains(":") && !host.startsWith("[") ? "[" + host + "]" : host.toLowerCase(Locale.ROOT);
        return scheme + "://" + shown + (uri.getPort() > 0 ? ":" + uri.getPort() : "");
    }
    static boolean isOpen(String address) { return address.startsWith("http://"); }
    static String name(String address) { return address.substring(address.indexOf("://") + 3); }
}
