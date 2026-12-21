import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/tool_page.dart';
import '../../books.dart';
import '../../presets.dart';
import '../library/covers.dart';
import 'conversations.dart';

class TurnTools extends StatelessWidget {
  const TurnTools(this.d, this.page, {super.key});
  final Display d;
  final Destination page;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    final p = c.profile;
    final s = c.nav.data;
    final chats = context.read<Conversations>();
    final index = p.pick('version');
    void change(int delta) {
      final i = (index + delta) % variants.length;
      s.answer = variants[i];
      p.choose('version', i);
    }

    void edit(bool rerun) {
      if (p.value('Your question').trim().isNotEmpty) {
        s.prompt = p.value('Your question').trim();
      }
      if (rerun) change(1);
      if (!c.nav.returnTo(Destination.turns)) c.nav.go(Destination.turns);
    }

    if (page == Destination.rewrite) {
      return ToolPage(
        d,
        'Edit message',
        'Ask it another way',
        'Keep the earlier answer in Versions.',
        icon: Icons.edit_outlined,
        controls: [
          c.field('Your question', lines: 4),
          c.button('Save edit', () => edit(false)),
          ToolRow(d, 'Update and rerun', () => edit(true), icon: Icons.refresh),
        ],
      );
    }
    final cite = ToolRow(
      d,
      'Chapter 6 · The river gate',
      () => c.nav.go(Destination.scenePassage, id: 1),
      icon: Icons.menu_book,
    );
    if (page == Destination.compare) {
      return ToolPage(
        d,
        'Compare answers',
        question,
        'Two saved answers · No new request',
        lead: c.quote('Version 1   ·   ${s.current.title}', variants[1]),
        controls: [
          c.quote('Version 2   ·   ${s.current.title}', variants[2]),
          cite,
          ...c.choose('preferred', ['Keep first', 'Keep second']),
          c.link(
            Destination.approval,
            'Review before another request',
            Icons.shield_outlined,
            'Ask a different model',
          ),
        ],
      );
    }
    final continued = p.on('continued$index');
    return ToolPage(
      d,
      'Conversation',
      s.prompt,
      'Through Chapter 7',
      icon: Icons.format_quote,
      controls: [
        Row(
          children: [
            circle(
              'Previous version',
              Icons.chevron_left,
              () => change(-1),
              first: true,
            ),
            Expanded(
              child: text(
                'Answer ${index + 1} of 3',
                d.meta,
                color: gold,
                align: TextAlign.center,
              ),
            ),
            circle('Next version', Icons.chevron_right, () => change(1)),
          ],
        ),
        c.note(variants[index]),
        if (continued)
          c.note('The watch had already ended. Jory was free to leave.')
        else
          ToolRow(
            d,
            'Continue answer',
            () => p.toggle('continued$index'),
            icon: Icons.add,
          ),
        ToolRow(
          d,
          'Use this answer',
          () => p.toggle('answerTools'),
          subtitle: p.on('copied$index')
              ? 'Copied in preview'
              : 'Copy, quote or give feedback',
          icon: Icons.more_horiz,
        ),
        if (p.on('answerTools')) ...[
          ToolRow(d, 'Copy answer', () {
            if (!p.on('copied$index')) p.toggle('copied$index');
          }, icon: Icons.copy),
          ToolRow(d, 'Quote in a new message', () {
            if (!chats.attachments.contains(variants[index])) {
              chats.attach(variants[index]);
            }
            c.nav.open(Scene.ask);
          }, icon: Icons.format_quote),
          c.cycle('feedback$index', 'Private feedback', [
            'None',
            'Helpful',
            'Missed the point',
          ]),
          c.confirm(
            'Remove answer',
            'Keep later follow-ups in the conversation.',
            'Answer removed',
          ),
        ],
        cite,
        Wrap(
          spacing: 10,
          runSpacing: 6,
          children: [
            action('Regenerate', Icons.refresh, () => change(1)),
            action('Edit', Icons.edit_outlined, () {
              p.enter('Your question', s.prompt);
              c.nav.go(Destination.rewrite);
            }),
          ],
        ),
        ToolRow(d, 'Fork this conversation', () {
          chats.duplicate(fork: true);
          c.nav.go(Destination.sceneHistory);
        }, icon: Icons.copy),
        c.link(Destination.compare, null, Icons.auto_awesome_outlined),
        c.link(Destination.receipt, null, Icons.info_outline),
      ],
    );
  }
}
