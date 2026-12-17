package com.wordperch.app;

import android.content.res.AssetManager;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.graphics.text.LineBreaker;
import android.graphics.text.MeasuredText;
import android.os.Build;
import android.text.Layout;
import android.text.StaticLayout;
import android.text.TextPaint;
import androidx.annotation.RequiresApi;
import io.flutter.FlutterInjector;
import io.flutter.plugin.common.BinaryMessenger;
import io.flutter.plugin.common.MethodChannel;
import io.flutter.plugin.common.StandardMethodCodec;
import java.util.ArrayList;
import java.util.List;

/** Android's paragraph hyphenation dictionary. No chapter data leaves the process. */
final class ParagraphBridge {
    private final MethodChannel channel;
    private final AssetManager assets;
    private final String serif;
    private final String sans;

    ParagraphBridge(AssetManager assets, BinaryMessenger messenger) {
        this.assets = assets;
        var loader = FlutterInjector.instance().flutterLoader();
        serif = loader.getLookupKeyForAsset("assets/newsreader.ttf");
        sans = loader.getLookupKeyForAsset("assets/inter.ttf");
        channel = new MethodChannel(messenger, "wordperch/paragraph",
                StandardMethodCodec.INSTANCE, messenger.makeBackgroundTaskQueue());
        channel.setMethodCallHandler((call, result) -> {
            if (!call.method.equals("breaks")) {
                result.notImplemented();
                return;
            }
            try {
                String text = call.argument("text");
                double width = call.argument("width");
                double size = call.argument("size");
                double spacing = call.argument("letterSpacing");
                double word = call.argument("wordSpacing");
                String family = call.argument("family");
                // Use subpixel metrics even when the device uses a fractional density.
                var paint = new TextPaint(Paint.ANTI_ALIAS_FLAG | Paint.SUBPIXEL_TEXT_FLAG);
                paint.setTextSize((float) size * 4);
                paint.setLetterSpacing((float) spacing);
                if (Build.VERSION.SDK_INT >= 29) paint.setWordSpacing((float) word * 4);
                paint.setFakeBoldText(Boolean.TRUE.equals(call.argument("bold")));
                if ("Newsreader".equals(family) || "Inter".equals(family)) {
                    paint.setTypeface(Typeface.createFromAsset(assets,
                            "Newsreader".equals(family) ? serif : sans));
                }
                result.success(breaks(text, paint, (int) (width * 4)));
            } catch (RuntimeException unavailable) {
                result.success(java.util.Collections.emptyList());
            }
        });
    }

    void dispose() {
        channel.setMethodCallHandler(null);
    }

    static List<Integer> breaks(String text, TextPaint paint, int width) {
        List<Integer> points = new ArrayList<>();
        if (width <= 0) return points;
        if (Build.VERSION.SDK_INT >= 29) {
            Modern.collect(text, paint, width, points);
        } else {
            legacy(text, paint, width, points);
        }
        return points;
    }

    @RequiresApi(29)
    private static class Modern {
        static void collect(String text, TextPaint paint, int width, List<Integer> points) {
            var constraints = new LineBreaker.ParagraphConstraints();
            constraints.setWidth(width);
            var breaker = new LineBreaker.Builder()
                    .setBreakStrategy(LineBreaker.BREAK_STRATEGY_HIGH_QUALITY)
                    .setHyphenationFrequency(LineBreaker.HYPHENATION_FREQUENCY_NORMAL)
                    .build();
            for (int start = 0; start < text.length();) {
                int end = text.indexOf('\n', start);
                if (end < 0) end = text.length();
                if (end > start) {
                    var chars = text.substring(start, end).toCharArray();
                    var measured = new MeasuredText.Builder(chars)
                            .appendStyleRun(paint, chars.length, false)
                            .setComputeHyphenation(true).build();
                    var lines = breaker.computeLineBreaks(measured, constraints, 0);
                    for (int i = 0; i < lines.getLineCount(); i++) {
                        if (lines.getEndLineHyphenEdit(i) == Paint.END_HYPHEN_EDIT_INSERT_HYPHEN) {
                            points.add(start + lines.getLineBreakOffset(i));
                        }
                    }
                }
                start = end + 1;
            }
        }
    }

    // API 26–28 do not expose the hyphen edit. Only accept a break inside
    // an alphabetic word that could fit a full line, never emergency wraps.
    static void legacy(String text, TextPaint paint, int width, List<Integer> points) {
        var layout = StaticLayout.Builder.obtain(text, 0, text.length(), paint, width)
                .setBreakStrategy(Layout.BREAK_STRATEGY_HIGH_QUALITY)
                .setHyphenationFrequency(Layout.HYPHENATION_FREQUENCY_NORMAL).build();
        int skip = 0;
        for (int i = 0; i + 1 < layout.getLineCount(); i++) {
            int at = layout.getLineEnd(i);
            if (at <= skip || at >= text.length() || !Character.isLetter(text.charAt(at - 1))
                    || !Character.isLetter(text.charAt(at))) continue;
            var script = Character.UnicodeScript.of(text.charAt(at));
            if (script != Character.UnicodeScript.LATIN && script != Character.UnicodeScript.GREEK
                    && script != Character.UnicodeScript.CYRILLIC) continue;
            int a = at, b = at;
            while (a > 0 && Character.isLetter(text.charAt(a - 1))) a--;
            while (b < text.length() && Character.isLetter(text.charAt(b))) b++;
            skip = b;
            if (paint.measureText(text, a, b) <= width) points.add(at);
        }
    }
}
