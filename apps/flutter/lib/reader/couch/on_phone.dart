import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../guest/hand_panel.dart';
import '../library_session.dart';

export '../guest/hand_panel.dart' show HandKind;

class OnPhone extends StatelessWidget {
  const OnPhone(
    this.session,
    this.kind, {
    required this.offer,
    this.book,
    this.target,
    this.title,
    super.key,
  });
  final LibrarySession session;
  final HandKind kind;
  final String? book, target, title;
  final Widget Function(VoidCallback go) offer;

  @override
  Widget build(BuildContext context) {
    final guest = session.tv?.guest;
    if (guest == null) return const SizedBox.shrink();
    return ListenableBuilder(
      listenable: guest,
      builder: (context, _) => guest.canHandOver
          ? offer(
              () => unawaited(
                continueOnPhone(
                  context,
                  guest,
                  kind,
                  book: book,
                  target: target,
                  title: title,
                ),
              ),
            )
          : const SizedBox.shrink(),
    );
  }
}
