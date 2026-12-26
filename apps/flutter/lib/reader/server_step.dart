import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/readable_text.dart';
import '../ui/scan_code.dart';
import 'front/couch/connect.dart';
import 'i18n/language.dart';
import 'page_icons.dart';

class ServerStep extends StatelessWidget {
  const ServerStep({
    required this.tv,
    required this.title,
    required this.body,
    required this.content,
    required this.button,
    required this.submit,
    this.alternate,
    this.problem,
    this.focusButton = false,
    this.calm = false,
    this.typed,
    super.key,
  });
  final TextEditingController? typed;
  final bool tv, focusButton, calm;
  final String title, body, button;
  final String? problem;
  final VoidCallback? submit, alternate;
  final Widget content;

  @override
  Widget build(BuildContext context) {
    if (tv) return CouchServerStep(this);
    final tones = Tones.of(context);
    final quiet = tones.isDark ? const Color(0xffa1a1a6) : tones.secondary;
    final phone = MediaQuery.sizeOf(context).shortestSide < 600;
    final space = phone ? 10.0 : 12.0;
    final height = phone ? 50.0 : 46.0;
    const label = 16.0;
    return LayoutBuilder(
      builder: (context, bounds) {
        final padding = EdgeInsets.symmetric(
          horizontal: phone ? 20 : 40,
          vertical: phone ? 59 : 24,
        );
        return SingleChildScrollView(
          padding: padding,
          child: ConstrainedBox(
            constraints: BoxConstraints(
              minHeight: (bounds.maxHeight - padding.vertical).clamp(
                0.0,
                double.infinity,
              ),
            ),
            child: Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 520),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  spacing: space,
                  children: [
                    Center(
                      child: PageIcon.bookOpen.glyph(tones.secondary, size: 40),
                    ),
                    Semantics(
                      header: true,
                      child: Text(
                        title,
                        style:
                            type(
                              phone ? 34 : 30,
                              color: tones.ink,
                              bold: true,
                            ).copyWith(
                              fontWeight: FontWeight.w700,
                              letterSpacing: 0,
                              fontVariations: const [
                                FontVariation('wght', 700),
                              ],
                            ),
                        textAlign: TextAlign.center,
                      ),
                    ),
                    Text(
                      body,
                      style: type(
                        onPhone(context, 17, 16),
                        color: quiet,
                      ).copyWith(letterSpacing: 0),
                      textAlign: TextAlign.center,
                    ),
                    content,
                    if (problem != null)
                      Semantics(
                        liveRegion: true,
                        child: Text(
                          problem!,
                          style: type(
                            onPhone(context, 13, 14),
                            color: Theme.of(context).colorScheme.error,
                          ),
                          textAlign: TextAlign.center,
                        ),
                      ),
                    FilledButton(
                      autofocus: focusButton,
                      onPressed: submit,
                      style:
                          FilledButton.styleFrom(
                            backgroundColor: tones.ink,
                            foregroundColor: tones.canvas,
                            minimumSize: Size(0, height),
                            textStyle: type(label, bold: true),
                          ).copyWith(
                            side: WidgetStateProperty.resolveWith(
                              (s) => s.contains(WidgetState.focused)
                                  ? BorderSide(color: tones.accent, width: 3)
                                  : null,
                            ),
                          ),
                      child: Text(button),
                    ),
                    if (alternate != null)
                      TextButton(
                        onPressed: alternate,
                        style: TextButton.styleFrom(
                          foregroundColor: tones.ink,
                          backgroundColor: tones.control,
                          minimumSize: Size(0, height),
                          textStyle: type(label, bold: true),
                        ),
                        child: Text(context.words.setupUseAnotherAddress),
                      ),
                  ],
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}

class FinishOnWeb extends StatelessWidget {
  const FinishOnWeb({
    required this.tv,
    required this.link,
    required this.retry,
    required this.another,
    required this.busy,
    this.problem,
    super.key,
  });
  final bool tv, busy;
  final String link;
  final String? problem;
  final VoidCallback retry;
  final VoidCallback? another;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return ServerStep(
      tv: tv,
      title: w.setupFinishWebTitle,
      body: tv ? w.setupFinishWebBodyTv : w.setupFinishWebBody,
      content: tv
          ? CouchLink(link)
          : Column(
              spacing: 10,
              children: [
                ScanCode(link, w.setupFinishWebQr, side: 168),
                ReadableText(
                  link,
                  style: type(
                    onPhone(context, 17, 16),
                    color: Tones.of(context).ink,
                    bold: true,
                  ),
                  textAlign: TextAlign.center,
                ),
              ],
            ),
      problem: problem,
      button: busy ? w.setupChecking : w.setupCheckAgain,
      submit: busy ? null : retry,
      focusButton: tv,
      alternate: busy ? null : another,
    );
  }
}
