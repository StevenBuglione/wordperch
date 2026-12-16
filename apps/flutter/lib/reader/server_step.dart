import 'page_icons.dart';
import 'package:flutter/material.dart';
import '../kit.dart';
import '../ui/scan_code.dart';
import 'i18n/language.dart';

/// The two first-run steps share the same device metrics, margins and heading.
/// Let the whole step scroll when a keyboard or increased text reduces space.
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
    super.key,
  });
  final bool tv, focusButton;
  final String title, body, button;
  final String? problem;
  final VoidCallback? submit, alternate;
  final Widget content;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final quiet = tones == Tones.dark
        ? const Color(0xffa1a1a6)
        : tones.secondary;
    final phone = !tv && MediaQuery.sizeOf(context).shortestSide < 600;
    final space = tv
        ? 20.0
        : phone
        ? 10.0
        : 12.0;
    final height = tv
        ? 64.0
        : phone
        ? 50.0
        : 46.0;
    final label = tv ? 24.0 : 16.0;
    return LayoutBuilder(
      builder: (context, bounds) {
        final padding = EdgeInsets.symmetric(
          horizontal: tv
              ? 90
              : phone
              ? 20
              : 40,
          vertical: tv
              ? 60
              : phone
              ? 59
              : 24,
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
                constraints: BoxConstraints(maxWidth: tv ? 900 : 520),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  spacing: space,
                  children: [
                    Center(
                      child: PageIcon.bookOpen.glyph(
                        tones.secondary,
                        size: tv ? 56 : 40,
                      ),
                    ),
                    Semantics(
                      header: true,
                      child: Text(
                        title,
                        style:
                            type(
                              tv
                                  ? 56
                                  : phone
                                  ? 34
                                  : 30,
                              color: tones.ink,
                              bold: true,
                            ).copyWith(
                              fontWeight: FontWeight.w700,
                              letterSpacing: 0,
                              fontVariations: const [
                                FontVariation("wght", 700),
                              ],
                            ),
                        textAlign: TextAlign.center,
                      ),
                    ),
                    Text(
                      body,
                      style: type(
                        tv ? 26 : 16,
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
                            tv ? 22 : 14,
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
                                  ? BorderSide(
                                      color: tones.accent,
                                      width: tv ? 5 : 3,
                                    )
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
      content: Column(
        spacing: tv ? 20 : 10,
        children: [
          ScanCode(link, w.setupFinishWebQr, side: tv ? 220 : 168),
          SelectableText(
            link,
            style: type(tv ? 26 : 16, color: Tones.of(context).ink, bold: true),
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
