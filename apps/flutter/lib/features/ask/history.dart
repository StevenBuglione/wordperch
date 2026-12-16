import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../kit.dart';
import '../../presets.dart';
import '../../ui/tool_page.dart';
import '../../ui/controls.dart';
import '../library/covers.dart';
import '../../books.dart';
import 'conversations.dart';

void history(BuildContext c, Session data, Open open) {
  final d = MediaQuery.sizeOf(c);
  final nav = c.read<AppNavigation>();
  if (d.width >= 1800) {
    nav.go(Destination.sceneHistory);
    return;
  }
  sheet(
    c,
    'Recent chats',
    HistoryList(
      Display.fromSize(d.width, d.height),
      close: () => Navigator.pop(c),
    ),
  );
}

class HistoryList extends StatelessWidget {
  const HistoryList(this.d, {super.key, this.close});
  final Display d;
  final VoidCallback? close;
  @override
  Widget build(BuildContext context) {
    final store = context.watch<Conversations>();
    final nav = context.read<AppNavigation>();
    void resume(Thread t) {
      close?.call();
      store.open(t);
      nav.data.scope = t.turns.lastOrNull?.scope ?? ReadingScope.from(t.book);
      if (t.turns.isEmpty) {
        nav.open(Scene.ask);
        return;
      }
      nav.data.prompt = t.turns.last.prompt;
      nav.data.answer = t.turns.last.answer;
      nav.open(Scene.answer);
    }

    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Expanded(
              child: TextFormField(
                initialValue: store.query,
                onChanged: store.search,
                style: type(16),
                decoration: const InputDecoration(
                  prefixIcon: Icon(Icons.search),
                  hintText: 'Find a chat',
                  border: InputBorder.none,
                ),
              ),
            ),
            circle('New chat', Icons.edit_outlined, () {
              close?.call();
              store.start();
              nav.data.contextBook = null;
              nav.open(Scene.ask);
            }, primary: true),
          ],
        ),
        gap(12),
        Wrap(
          spacing: 5,
          children: [
            for (final group in HistoryGroup.values)
              action(
                group.name[0].toUpperCase() + group.name.substring(1),
                null,
                () => store.filter(group),
                primary: group == store.group,
                flat: group != store.group,
              ),
          ],
        ),
        gap(12),
        if (store.results.isEmpty)
          text('No matching conversations', d.meta, color: muted),
        for (final t in store.results) ...[
          Row(
            children: [
              Expanded(
                child: Press(
                  t.title,
                  () => resume(t),
                  Padding(
                    padding: const EdgeInsets.symmetric(vertical: 15),
                    child: Row(
                      children: [
                        if (t.pinned) ...[
                          const Icon(
                            Icons.push_pin_outlined,
                            size: 18,
                            color: gold,
                          ),
                          gap(8),
                        ],
                        Expanded(
                          child: text(
                            t.title,
                            d.meta,
                            lines: 2,
                            bold: t.unread,
                          ),
                        ),
                        if (t.unread)
                          const Icon(Icons.circle, size: 9, color: gold),
                      ],
                    ),
                  ),
                ),
              ),
              circle('Options for ${t.title}', Icons.more_horiz, () {
                close?.call();
                store.open(t);
                nav.go(Destination.manageChat);
              }, flat: true),
            ],
          ),
        ],
      ],
    );
  }
}

class ChatOptions extends StatelessWidget {
  const ChatOptions(this.d, {super.key});
  final Display d;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    final p = c.profile;
    final chats = context.watch<Conversations>();
    final t = chats.current;
    void change(bool pin) => chats.edit((t) {
      if (pin) {
        t.pinned = !t.pinned;
      } else {
        t.archived = !t.archived;
      }
    });
    void finish() {
      c.nav.go(Destination.sceneHistory);
    }

    return ToolPage(
      d,
      'Conversation',
      t.title,
      'Only this thread will change.',
      icon: Icons.chat_bubble_outline,
      controls: [
        ToolRow(
          d,
          t.pinned ? 'Unpin' : 'Pin to top',
          () => change(true),
          icon: Icons.star_border,
          first: true,
        ),
        ToolRow(d, t.archived ? 'Restore' : 'Archive', () {
          change(false);
          finish();
        }, icon: Icons.history),
        ToolRow(d, 'Rename', () {
          p.enter('Conversation title', t.title);
          p.toggle('renaming');
        }, icon: Icons.edit_outlined),
        if (p.on('renaming')) ...[
          c.field('Conversation title'),
          if (p.value('Conversation title').trim().isNotEmpty)
            c.button('Save name', () {
              chats.edit((t) => t.title = p.value('Conversation title').trim());
              p.toggle('renaming');
            }),
        ],
        ToolRow(
          d,
          t.unread ? 'Mark read' : 'Mark unread',
          () => chats.edit((t) => t.unread = !t.unread),
          icon: Icons.notifications_none,
        ),
        c.confirm(
          'Export this chat',
          'Markdown with source links. Private account details stay out.',
          'Markdown ready',
        ),
        ToolRow(d, 'Duplicate', () {
          chats.duplicate();
          finish();
        }, icon: Icons.copy),
        c.link(
          Destination.turns,
          'See earlier answers',
          Icons.chat_bubble_outline,
        ),
        if (p.on('Remove')) ...[
          c.note('Remove this sample chat from your history?'),
          c.button('Confirm removal', () {
            chats.remove();
            p.toggle('Remove');
            finish();
          }, Icons.delete_outline),
        ] else
          ToolRow(
            d,
            'Remove chat',
            () => p.toggle('Remove'),
            icon: Icons.delete_outline,
          ),
      ],
    );
  }
}
