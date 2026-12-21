import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/tool_page.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import '../library/covers.dart';
import '../reader/reading_controller.dart';
import 'settings.dart' show SectionList;

const editorNotice =
    'AppFlowy Editor is included under MPL 2.0. Source and license available at https://github.com/AppFlowy-IO/appflowy-editor/tree/81427fbf5bb9a744bf59d5559a1dd57c8902ecc6';
const leaveActions = ['Sign out', 'Change server', 'Delete profile'];

class Preferences extends StatelessWidget {
  const Preferences(this.d, this.page, this.select, {super.key});
  final Display d;
  final Destination page;
  final ValueChanged<Destination> select;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d, select: select);
    final p = c.profile;
    final link = c.link, toggle = c.toggle;
    return SectionList(d, switch (page) {
      Destination.readingPrefs || Destination.typeface => _reading(c),
      Destination.appearance => [
        link(
          Destination.personalize,
          'Collections, seasons and audio',
          Icons.home_outlined,
        ),
        toggle('Plain page', 'Remove the cover tint behind text samples'),
        toggle('Hide suggestions', 'Keep Home focused on my library'),
        toggle('Reduce motion'),
        link(Destination.access, null, Icons.accessibility_new),
      ],
      Destination.intelligence => [
        link(
          Destination.accounts,
          p.linked.isEmpty ? 'Connect your first account' : p.linked.join(', '),
          Icons.power_outlined,
        ),
        link(
          Destination.models,
          'Default and per-book choices',
          Icons.auto_awesome_outlined,
        ),
        link(Destination.budget, 'Plans, limits and receipts', Icons.history),
        link(Destination.preferences, null, Icons.chat_bubble_outline),
        link(Destination.activity, null, Icons.graphic_eq),
        link(Destination.spoilers, null, Icons.visibility_outlined),
      ],
      Destination.voicePrefs => [
        link(
          Destination.sound,
          'Listen and read along',
          Icons.headphones_outlined,
        ),
        c.cycle('voiceInput', 'Input', [
          'Push to talk',
          'Hands free after starting',
        ]),
        toggle('Show transcript'),
        toggle('Confirm changes aloud'),
        link(Destination.command, 'Try saving a bookmark', Icons.mic_none),
      ],
      Destination.notePrefs => [
        link(
          Destination.transfer,
          'Bring in a backup or save a copy',
          Icons.download,
        ),
        c.cycle('noteSort', 'Order', [
          'Last edited',
          'Book order',
          'Newest first',
        ]),
        link(Destination.suggestions),
        link(Destination.outbox),
        link(Destination.automation),
      ],
      Destination.spoilers => [
        c.note(
          'Answers stop at the last passage you’ve read. A jump ahead doesn’t count as reading.',
        ),
        toggle('Hide character hints'),
        toggle('Keep notes out of answers'),
        _exclude(c),
        link(
          Destination.evidence,
          'See how a missing source appears',
          Icons.menu_book,
        ),
      ],
      Destination.devices => [
        link(Destination.pairDevice, 'Connect with a short code', Icons.tv),
        toggle('Living room TV', 'Ask before sharing'),
        link(Destination.approval),
        link(Destination.send),
        link(Destination.offline),
      ],
      Destination.notifications => [
        link(
          Destination.alerts,
          p.on('Read alerts') ? 'All caught up' : 'Two unread',
          Icons.notifications_none,
        ),
        toggle('Daily reading reminder'),
        if (p.on('Daily reading reminder'))
          c.cycle('remind', 'Time', ['8 pm', '7 am', 'Noon']),
        toggle('Review cards'),
        toggle('Library updates'),
        toggle('Quiet during playback'),
      ],
      Destination.server => [
        link(
          Destination.sources,
          'Priority and matching',
          Icons.local_library_outlined,
        ),
        link(Destination.syncPage),
        link(Destination.plugins),
        link(Destination.inbox),
        link(Destination.fix),
        if (p.admin) link(Destination.admin, null, Icons.dns_outlined),
      ],
      Destination.privacy => [
        toggle('Keep my reading history private'),
        _exclude(c),
        link(Destination.spoilers),
        link(Destination.token),
        link(
          Destination.receipt,
          'Review what a model received',
          Icons.history,
        ),
        c.confirm(
          'Forget this book',
          'Remove its sample history from this profile.',
          'History removed',
        ),
      ],
      Destination.links => [
        link(
          Destination.linkLibrary,
          'Kavita · Reconnect',
          Icons.local_library_outlined,
        ),
        link(Destination.accounts),
        link(Destination.syncService, 'E-readers and reading apps', Icons.sync),
        link(
          Destination.token,
          'Review or remove app access',
          Icons.lock_outline,
        ),
      ],
      Destination.identity => [
        c.note('${p.name}   ·   ${p.admin ? "Administrator" : "Reader"}'),
        link(Destination.family, null, Icons.people_outline),
        for (final (i, label) in leaveActions.indexed)
          ToolRow(d, label, () {
            p.choose('leave', i);
            select(Destination.depart);
          }, icon: i == 2 ? Icons.delete_outline : Icons.person_outline),
      ],
      Destination.about => [
        c.note('Beta   ·   Design preview'),
        c.button(
          'Open source licenses',
          () => showLicensePage(
            context: context,
            applicationName: 'WordPerch',
            applicationLegalese: editorNotice,
          ),
          Icons.description_outlined,
        ),
        link(Destination.welcome, 'Get started', Icons.menu_book),
        link(Destination.fix, 'Troubleshoot a connection', Icons.info_outline),
        link(Destination.access),
        c.field('What could be better?', lines: 3),
        c.confirm(
          'Review feedback',
          'Only this message would be shared with your administrator.',
          'Feedback saved',
        ),
      ],
      Destination.stats => _stats(c),
      _ => throw StateError('Unknown preference'),
    });
  }

  Widget _exclude(Controls c) {
    final key = 'exclude:${c.nav.data.book}';
    return ToolRow(
      d,
      'Exclude this book',
      () => c.profile.toggle(key),
      subtitle: c.nav.data.current.title,
      checked: c.profile.on(key),
    );
  }

  List<Widget> _stats(Controls c) {
    final goal = [25, 30, 45][c.profile.pick('daily')];
    return [
      text('18 of $goal minutes', d.titleSize * .82, book: true),
      c.meter(18 / goal),
      c.cycle('daily', 'Daily goal', [
        '25 minutes',
        '30 minutes',
        '45 minutes',
      ]),
      c.link(Destination.year, null, Icons.star_outline),
      c.link(Destination.finished, 'Record a finish', Icons.menu_book),
      c.link(Destination.goal, null, Icons.check),
    ];
  }

  List<Widget> _reading(Controls c) {
    final r = c.context.watch<ReaderPreferences>();
    final p = c.profile;
    final data = c.nav.data;
    final size = d.meta + 4 + r.font * 3 + (p.on('Larger type') ? 4 : 0);
    return [
      ClipRRect(
        borderRadius: BorderRadius.circular(18),
        child: Stack(
          children: [
            if (!p.on('Plain page'))
              Positioned.fill(
                child: Opacity(
                  opacity: .5,
                  child: ClipRect(
                    child: OverflowBox(
                      maxHeight: 1100,
                      child: Jacket(
                        data.book,
                        d.w,
                        height: d.w * 1.42,
                        light: true,
                      ),
                    ),
                  ),
                ),
              ),
            Padding(
              padding: EdgeInsets.fromLTRB(
                d.meta * 1.25,
                d.meta * 1.25,
                d.mobile ? d.meta : d.w * .11,
                d.meta * 1.25,
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text('Chapter 7   ·   The crossing', d.meta, color: gold),
                  gap(10),
                  text(
                    passage,
                    size,
                    book: r.face == 0,
                    height: r.space ? 1.7 : 1.35,
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
      OptionDial(
        d,
        'Typeface',
        ['Book serif', 'Sans serif'],
        r.face,
        (i) => r.change(() => r.face = i),
      ),
      OptionDial(
        d,
        'Text size',
        ['Regular', 'Large', 'Extra large'],
        r.font,
        (i) => r.change(() => r.font = i),
      ),
      ToolRow(
        d,
        'More line spacing',
        () => r.change(() => r.space = !r.space),
        checked: r.space,
      ),
      if (page == Destination.readingPrefs) ...[
        c.link(
          Destination.typeface,
          'Page style and font library',
          Icons.text_fields,
        ),
        c.heading('Reading modes'),
        ToolRow(
          d,
          'Focus speed',
          () => r.change(
            () => data.wpm =
                [
                  250,
                  300,
                  350,
                  400,
                  500,
                  600,
                ].where((n) => n > data.wpm).firstOrNull ??
                250,
          ),
          value: '${data.wpm} words per minute',
        ),
        c.link(
          Destination.display,
          'Pivot and progress colors',
          Icons.visibility_outlined,
        ),
        c.link(
          Destination.sound,
          'Voice, music and speed',
          Icons.headphones_outlined,
        ),
      ] else ...[
        c.toggle('Plain page'),
        c.toggle('Sample font installed', 'Serif · Regular and italic'),
      ],
    ];
  }
}
