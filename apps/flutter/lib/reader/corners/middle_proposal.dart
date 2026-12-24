import 'package:flutter/widgets.dart';

import '../reading_session.dart';

typedef ProposedMiddles =
    ({Widget? top, Widget? bottom}) Function(ReadingSession reader);

typedef ProposedEnd = Widget? Function(ReadingSession reader, int section);

class MiddleProposal extends InheritedWidget {
  const MiddleProposal(
    this.middles, {
    this.end,
    required super.child,
    super.key,
  });
  final ProposedMiddles middles;
  final ProposedEnd? end;

  static Widget? endOf(
    BuildContext context,
    ReadingSession reader,
    int section,
  ) => context.dependOnInheritedWidgetOfExactType<MiddleProposal>()?.end?.call(
    reader,
    section,
  );

  static ({Widget? top, Widget? bottom}) of(
    BuildContext context,
    ReadingSession reader,
  ) =>
      context.dependOnInheritedWidgetOfExactType<MiddleProposal>()?.middles(
        reader,
      ) ??
      (top: null, bottom: null);

  @override
  bool updateShouldNotify(MiddleProposal old) =>
      old.middles != middles || old.end != end;
}
