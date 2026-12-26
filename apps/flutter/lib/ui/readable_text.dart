import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

class ReadableText extends StatelessWidget {
  const ReadableText(
    this.words, {
    this.style,
    this.textAlign,
    this.heading = false,
    @visibleForTesting this.browser = kIsWeb,
    super.key,
  });

  final String words;
  final TextStyle? style;
  final TextAlign? textAlign;
  final bool heading, browser;

  @override
  Widget build(BuildContext context) => Semantics(
    container: browser || heading,
    header: heading,
    headingLevel: heading ? 2 : null,
    excludeSemantics: browser,
    label: browser ? words : null,
    child: SelectableText(words, style: style, textAlign: textAlign),
  );
}
