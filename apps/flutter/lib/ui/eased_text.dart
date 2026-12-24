import 'dart:math' as math;

import 'package:flutter/widgets.dart';

class EasedText extends StatelessWidget {
  const EasedText(this.child, {super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final media = MediaQuery.of(context);
    if (media.textScaler is EasedScaler || media.textScaler.scale(17) <= 17) {
      return child;
    }
    return MediaQuery(
      data: media.copyWith(textScaler: EasedScaler(media.textScaler)),
      child: child,
    );
  }
}

class EasedScaler extends TextScaler {
  const EasedScaler(this.chosen);
  final TextScaler chosen;

  static const body = 17.0;

  @override
  double scale(double fontSize) {
    if (fontSize <= body) return chosen.scale(fontSize);
    final large = chosen.scale(body);
    return large + (fontSize - body) / math.sqrt(large / body);
  }

  @override
  double get textScaleFactor => chosen.scale(body) / body;

  @override
  bool operator ==(Object other) =>
      other is EasedScaler && other.chosen == chosen;

  @override
  int get hashCode => chosen.hashCode;
}
