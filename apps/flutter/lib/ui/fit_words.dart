import 'package:flutter/widgets.dart';

import 'unbroken.dart';

class FitWords extends StatelessWidget {
  const FitWords(this.words, this.style, {this.align, super.key});
  final String words;
  final TextStyle style;
  final TextAlign? align;

  @override
  Widget build(BuildContext context) =>
      Unbroken.of(context, Text(words, style: style, textAlign: align));
}
