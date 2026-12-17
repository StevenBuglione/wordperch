import '../../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../kit.dart';
import '../../presets.dart';
import 'conversations.dart';

/// The phone keeps navigation within reach while the chat list scrolls.
class PhoneHistory extends StatelessWidget {
  const PhoneHistory(
    this.d,
    this.close,
    this.create,
    this.resume,
    this.manage, {
    super.key,
  });
  final Display d;
  final VoidCallback close, create;
  final ValueChanged<Thread> resume, manage;

  static const sections = {
    HistoryGroup.recent: 'All chats',
    HistoryGroup.study: 'Study sessions',
    HistoryGroup.archive: 'Archived',
  };

  @override
  Widget build(BuildContext context) {
    final store = context.watch<Conversations>();
    final gutter = d.short ? 16.0 : 23.0;
    final results = store.results;
    return Padding(
      padding: EdgeInsets.fromLTRB(d.side + gutter, d.top, gutter, d.bottom),
      child: Column(
        children: [
          SizedBox(
            height: d.short ? 54 : 62,
            child: between([
              text('Chats', 26, book: true, bold: true),
              circle('Close history', Icons.close, close, first: true),
            ]),
          ),
          Expanded(
            child: ListView(
              padding: EdgeInsets.zero,
              children: [
                if (store.query.isEmpty) ...[
                  gap(11),
                  text('Sections', 18, color: muted),
                  gap(12),
                  for (final entry in sections.entries)
                    Press(
                      entry.value,
                      () => store.filter(entry.key),
                      SizedBox(
                        height: 54,
                        child: Row(
                          children: [
                            const WpGlyph(
                              Icons.folder_outlined,
                              size: 24,
                              color: muted,
                            ),
                            gap(17),
                            Expanded(child: text(entry.value, 18, lines: 1)),
                            if (store.group == entry.key)
                              const WpGlyph(Icons.check, size: 18, color: gold),
                          ],
                        ),
                      ),
                      radius: 12,
                    ),
                ],
                gap(26),
                text(
                  store.query.isEmpty ? 'Recents' : 'Search results',
                  18,
                  color: muted,
                ),
                gap(11),
                if (results.isEmpty)
                  text('No matching chats', 17, color: muted),
                for (final t in results)
                  Row(
                    children: [
                      Expanded(
                        child: Press(
                          t.title,
                          () => resume(t),
                          ConstrainedBox(
                            constraints: const BoxConstraints(minHeight: 56),
                            child: Column(
                              mainAxisAlignment: MainAxisAlignment.center,
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                text(t.title, 18, lines: 1),
                                text(
                                  (t.turns.lastOrNull?.scope ??
                                          ReadingScope.from(t.book))
                                      .label,
                                  14,
                                  lines: 1,
                                  color: muted,
                                ),
                              ],
                            ),
                          ),
                          radius: 10,
                        ),
                      ),
                      gap(12),
                      if (t.unread)
                        const WpGlyph(
                          Icons.circle,
                          size: 10,
                          color: Color(0xff4794ef),
                        )
                      else if (t.pinned)
                        const WpGlyph(
                          Icons.star_outline,
                          size: 18,
                          color: muted,
                        ),
                      circle(
                        'Options for ${t.title}',
                        Icons.more_horiz,
                        () => manage(t),
                        flat: true,
                      ),
                    ],
                  ),
              ],
            ),
          ),
          SizedBox(
            height: 58,
            child: Row(
              children: [
                circle('Settings', Icons.settings_outlined, () {
                  final nav = context.read<AppNavigation>();
                  close();
                  nav.go(Destination.settings);
                }, size: 46),
                gap(10),
                Expanded(
                  child: DecoratedBox(
                    decoration: pane(line: const Color(0x24ffffff)),
                    child: TextFormField(
                      initialValue: store.query,
                      onChanged: store.search,
                      style: type(18),
                      decoration: const InputDecoration(
                        hintText: 'Search',
                        contentPadding: EdgeInsets.symmetric(horizontal: 14),
                        border: InputBorder.none,
                      ),
                    ),
                  ),
                ),
                gap(10),
                circle(
                  'New chat',
                  Icons.edit_outlined,
                  create,
                  primary: true,
                  size: 47,
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
