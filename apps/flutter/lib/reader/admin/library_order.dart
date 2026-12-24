import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/server_libraries.dart';
import '../i18n/language.dart';
import '../server/settings_list.dart';
import '../settings/route.dart';
import 'common.dart';
import 'library_words.dart';

Future<void> moveLibrary(
  OwnerSectionState page,
  List<ServerLibrary> all,
  int from,
  int to,
) async {
  if (from == to || page.busy) return;
  final ids = [for (final one in all) one.id];
  ids.insert(to, ids.removeAt(from));
  await page.send(Operation.adminLibraryOrder, body: {'ids': ids});
}

class LibraryOrder extends StatelessWidget {
  const LibraryOrder(this.page, this.libraries, this.open, {super.key});
  final OwnerSectionState page;
  final List<ServerLibrary> libraries;
  final ValueChanged<ServerLibrary> open;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final first = libraries.where((one) => one.first).toList();
    final others = libraries.where((one) => !one.first).toList();
    final moves = others.length > 1;
    return SettingsGroup(
      title: w.ownerLibraryYours,
      footer: moves ? w.ownerLibraryOrder : null,
      [
        for (final one in first) _line(context, one),
        if (moves)
          _Reorderable(
            others,
            (one) => _line(context, one),
            (from, to) => unawaited(moveLibrary(page, others, from, to)),
          )
        else
          for (final one in others) _line(context, one),
      ],
    );
  }

  Widget _line(BuildContext context, ServerLibrary library) {
    final w = context.words;
    return SettingsLine(
      library.name,
      value: switch (library.health) {
        LibraryHealth.fine =>
          library.books == null ? null : bookCount(context, library.books!),
        LibraryHealth.paused => w.ownerLibraryPaused,
        LibraryHealth.quiet => w.ownerLibraryQuiet,
        _ => w.ownerLibraryUnwellValue,
      },
      leading: LibraryTile(library.source, library.plugin),
      open: () => open(library),
    );
  }
}

class _Reorderable extends StatelessWidget {
  const _Reorderable(this.libraries, this.line, this.move);
  final List<ServerLibrary> libraries;
  final Widget Function(ServerLibrary library) line;
  final void Function(int from, int to) move;

  @override
  Widget build(BuildContext context) => ReorderableListView.builder(
    buildDefaultDragHandles: false,
    primary: false,
    shrinkWrap: true,
    padding: EdgeInsets.zero,
    physics: const NeverScrollableScrollPhysics(),
    itemCount: libraries.length,
    onReorderItem: move,
    proxyDecorator: (child, _, _) => Material(
      color: preferenceSurface(context, elevated: true),
      elevation: 6,
      borderRadius: BorderRadius.circular(14),
      child: child,
    ),
    itemBuilder: (context, i) => ReorderableDelayedDragStartListener(
      key: ValueKey(libraries[i].id),
      index: i,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (i > 0) const ListRule(ListMeasure.text),
          line(libraries[i]),
        ],
      ),
    ),
  );
}
