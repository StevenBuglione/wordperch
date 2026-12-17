import '../../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../kit.dart';
import '../../presets.dart';
import '../../ui/tool_page.dart';
import '../../ui/controls.dart';
import '../library/covers.dart';
import 'phone_history.dart';
import 'conversations.dart';

void history(BuildContext c, Display d) {
  // A phone handoff can mount before WebKit has resized the TV iframe.
  if (d.mobile) {
    Scaffold.of(c).openDrawer();
  } else if (d.couch) {
    c.read<AppNavigation>().go(Destination.sceneHistory);
  } else {
    sheet(c, 'Recent chats', HistoryList(d, close: () => Navigator.pop(c)));
  }
}

class ChatDrawer extends StatelessWidget {
  const ChatDrawer(this.d, {super.key});
  final Display d;
  @override
  Widget build(BuildContext context) => Drawer(
    width: d.short ? 380 : d.w - 46,
    shape: const RoundedRectangleBorder(),
    elevation: 0,
    backgroundColor: base,
    child: HistoryList(d, close: Scaffold.of(context).closeDrawer),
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

    void create() {
      close?.call();
      store.start();
      nav.data.contextBook = null;
      nav.open(Scene.ask);
    }

    void manage(Thread t) {
      close?.call();
      store.open(t);
      nav.go(Destination.manageChat);
    }

    if (d.mobile && close != null) {
      return PhoneHistory(d, close!, create, resume, manage);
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
                  prefixIcon: WpGlyph(Icons.search),
                  hintText: 'Find a chat',
                  border: InputBorder.none,
                ),
              ),
            ),
            circle('New chat', Icons.edit_outlined, create, primary: true),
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
                          const WpGlyph(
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
                          const WpGlyph(Icons.circle, size: 9, color: gold),
                      ],
                    ),
                  ),
                ),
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
