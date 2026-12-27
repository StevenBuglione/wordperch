import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/adaptive.dart';
import '../library_session.dart';
import '../shelves.dart';
import '../wide/library_find_field.dart';
import 'find_field.dart';
import 'library_answers.dart';
import 'library_find.dart';

class FindPage extends StatelessWidget {
  const FindPage(
    this.session,
    this.find,
    this.open, {
    required this.slivers,
    required this.hint,
    required this.top,
    required this.bottom,
    this.clip = Clip.hardEdge,
    super.key,
  });
  final LibrarySession session;
  final LibraryFind find;
  final BookAction open;
  final List<Widget> slivers;
  final String? hint;
  final Widget top, bottom;
  final Clip clip;

  bool _catches(BuildContext context) =>
      find.searching &&
      defaultTargetPlatform != TargetPlatform.iOS &&
      Navigator.canPop(context);

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: find,
    builder: (context, _) => PopScope(
      canPop: !_catches(context),
      onPopInvokedWithResult: (popped, _) {
        if (!popped) find.clear();
      },
      child: CustomScrollView(
        controller: find.list,
        clipBehavior: clip,
        keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
        slivers: [
          SliverToBoxAdapter(child: top),
          if (hint case final words?)
            SliverToBoxAdapter(
              child: Padding(
                padding: const EdgeInsets.only(top: 6, bottom: 14),
                child: displayOf(context).roomy
                    ? WideFind(find, words)
                    : FindField(find, words),
              ),
            ),
          if (find.searching)
            LibraryAnswers(session, find, open)
          else
            ...slivers,
          SliverToBoxAdapter(child: bottom),
        ],
      ),
    ),
  );
}
