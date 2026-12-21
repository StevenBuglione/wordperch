import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/tool_page.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import '../../presets.dart';
import 'conversations.dart';
import 'history.dart';
import 'turns.dart';

final agentTools = Destination.values
    .where((p) => p.area == Area.agent && p != Destination.chats)
    .toSet();

class AgentTools extends StatelessWidget {
  const AgentTools(this.d, this.page, {super.key});
  final Display d;
  final Destination page;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    final p = c.profile;
    final s = c.nav.data;
    final stopped = p.on('Stopped');
    final marked = s.marked;
    final link = c.link;
    return switch (page) {
      Destination.manageChat => ChatOptions(d),
      Destination.compose => _Sources(d),
      Destination.turns ||
      Destination.compare ||
      Destination.rewrite => TurnTools(d, page),
      Destination.receipt => ToolPage(
        d,
        'Turn usage',
        s.model,
        'Illustrative receipt · No request sent',
        icon: Icons.info_outline,
        controls: [
          c.heading('Model and account'),
          c.note(
            assistantModels.where((m) => m.$1 == s.model).firstOrNull?.$2 ??
                'Default plan',
          ),
          c.quote('Plan allowance', 'One answer   ·   2.8 seconds'),
          c.note('184 input tokens   ·   76 output tokens'),
          link(Destination.trace, 'Two passages used', Icons.menu_book),
          link(Destination.accounts, null, Icons.power_outlined),
        ],
      ),
      Destination.activity => ToolPage(
        d,
        'Activity',
        stopped ? 'Ready when you are' : 'Reading Chapter 7',
        'You can leave this screen and come back.',
        icon: Icons.auto_awesome,
        controls: [
          c.heading('Current task'),
          c.note(
            stopped
                ? 'Stopped · Your draft is saved'
                : 'Finding passages for a recap',
          ),
          c.button(
            stopped ? 'Try again' : 'Stop',
            () => p.toggle('Stopped'),
            stopped ? Icons.refresh : Icons.stop,
          ),
          link(Destination.trace, 'View sources and actions', Icons.list),
          c.heading('Earlier'),
          link(
            Destination.turns,
            'Mara and the key',
            Icons.check_circle_outline,
          ),
          link(
            Destination.recover,
            'Translation · Connection lost',
            Icons.wifi_off,
          ),
        ],
      ),
      Destination.trace => ToolPage(
        d,
        'How this answer was made',
        'Two passages used',
        'Only material through your place was searched.',
        icon: Icons.list,
        controls: [
          ToolRow(
            d,
            'Source activity',
            () => p.toggle('trace'),
            subtitle: p.on('trace') ? 'Hide steps' : 'Show two steps',
            icon: Icons.list,
          ),
          if (p.on('trace'))
            c.note(
              'Looked for the end of the watch, then checked who held the key. No later chapters were used.',
            ),
          for (final i in [1, 2])
            ToolRow(
              d,
              i == 1 ? 'Searched Chapter 6' : 'Checked Chapter 7',
              () => c.nav.go(Destination.scenePassage, id: i),
              subtitle: i == 1 ? 'Found Jory on watch' : 'Found the key',
              icon: Icons.check_circle_outline,
            ),
          link(
            Destination.sceneBond,
            null,
            Icons.people_outline,
            'Explore Mara and Jory',
          ),
          link(
            Destination.turns,
            'Return to the answer',
            Icons.chat_bubble_outline,
          ),
        ],
      ),
      Destination.recover => ToolPage(
        d,
        'Translation',
        'Your place is safe',
        'The connection stopped before the answer arrived. Your draft and selection are here.',
        icon: Icons.cloud_off,
        controls: [
          c.quote('Kept on this device', passage),
          link(
            Destination.word,
            'Works without a connection',
            Icons.menu_book,
            'Use dictionary',
          ),
          link(
            Destination.approval,
            'Check what would be sent',
            Icons.refresh,
            'Retry translation',
          ),
        ],
      ),
      Destination.command => ToolPage(
        d,
        'Voice',
        marked ? 'Bookmark added' : 'Bookmark this page?',
        'Chapter ${s.chapter + 1}   ·   ${s.current.title}',
        icon: Icons.graphic_eq,
        controls: [
          c.quote('You said', 'Please add a bookmark here.'),
          c.button(marked ? 'Undo' : 'Add bookmark', () {
            s.marked = !marked;
            p.toggle('Bookmarked');
          }, marked ? Icons.undo : Icons.bookmark_outline),
          link(
            Destination.after,
            null,
            Icons.close,
            marked ? 'End voice' : 'Cancel',
          ),
        ],
      ),
      Destination.after => ToolPage(
        d,
        'Voice ended',
        'Keep this conversation?',
        'Temporary by default. Save only the conversation you choose.',
        icon: Icons.mic_off_outlined,
        controls: [
          c.button('Save to Chats', () {
            context.read<Conversations>().record(
              s.book,
              'At the river gate',
              s.marked ? 'Bookmark added' : 'Bookmark this page?',
            );
            c.nav.go(Destination.sceneHistory);
          }, Icons.chat_bubble_outline),
          link(Destination.page, null, Icons.close, 'Discard'),
        ],
      ),
      Destination.models => ToolPage(
        d,
        'Intelligence',
        'How should I answer?',
        'Choose a default. You can change it for a single chat.',
        icon: Icons.auto_awesome_outlined,
        controls: [
          ToolRow(
            d,
            'Automatic',
            () {
              s.model = assistantModels.first.$1;
              p.choose('manual', 0);
            },
            subtitle: 'Use the default on my connected plan',
            checked: p.pick('manual') == 0,
            first: true,
          ),
          for (final (i, m) in assistantModels.indexed)
            ToolRow(
              d,
              m.$1,
              () {
                s.model = m.$1;
                p.choose('manual', i + 1);
              },
              subtitle: m.$2,
              checked: p.pick('manual') != 0 && s.model == m.$1,
            ),
          if (![3, 4].contains(p.pick('manual')))
            c.cycle('effort', 'Thinking', ['Medium', 'High', 'Low']),
          c.toggle('Only for this book'),
          link(Destination.accounts, null, Icons.power_outlined),
        ],
      ),
      Destination.preferences => ToolPage(
        d,
        'Chat',
        'Writing preferences',
        'Use the keyboard the way you like.',
        icon: Icons.settings_outlined,
        controls: [
          ToolRow(
            d,
            'Enter sends',
            () => p.toggle('newline'),
            subtitle: 'Use Shift and Enter for the other action',
            checked: !p.on('newline'),
            first: true,
          ),
          c.toggle('Queue while answering'),
          c.toggle('Show source activity'),
          link(Destination.models, null, Icons.auto_awesome_outlined),
        ],
      ),
      _ => throw StateError('Unknown agent tool'),
    };
  }
}

class _Sources extends StatelessWidget {
  const _Sources(this.d);
  final Display d;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    final chats = context.watch<Conversations>();
    final q = c.profile
        .value('Find a book, note or passage')
        .trim()
        .toLowerCase();
    final hits = contexts.where((s) => s.toLowerCase().contains(q));
    return ToolPage(
      d,
      'New message',
      'What should I use?',
      'Only selected material through your place is included.',
      lead: Jacket(c.nav.data.book, d.mobile ? 50 : 84),
      controls: [
        c.note(
          chats.attachments.isEmpty
              ? 'No sources selected'
              : '${chats.attachments.length} selected   ·   Through Chapter 7',
        ),
        c.field('Find a book, note or passage'),
        if (hits.isEmpty) c.note('No matching sources. Try a chapter or note.'),
        for (final item in hits)
          ToolRow(
            d,
            item,
            () => chats.attach(item),
            checked: chats.attachments.contains(item),
          ),
        c.button('Add to chat', () {
          if (!c.nav.returnTo(Destination.sceneChat) &&
              !c.nav.returnTo(Destination.sceneAsk)) {
            c.nav.open(Scene.ask);
          }
        }, Icons.chat_bubble_outline),
        c.heading('Start with a question'),
        c.link(
          Destination.sceneExplore,
          null,
          Icons.people_outline,
          'Explore a character',
        ),
        c.link(
          Destination.sceneQuiz,
          null,
          Icons.lightbulb_outline,
          'Quiz on this book',
        ),
        c.link(Destination.preferences, null, Icons.settings_outlined),
      ],
    );
  }
}
