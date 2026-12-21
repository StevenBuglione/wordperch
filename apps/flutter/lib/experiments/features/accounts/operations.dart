import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/tool_page.dart';
import '../library/covers.dart';
import 'settings.dart' show SectionList;

class Operations extends StatelessWidget {
  const Operations(this.d, this.page, this.select, {super.key});
  final Display d;
  final Destination page;
  final ValueChanged<Destination> select;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d, select: select);
    final p = c.profile;
    if (!p.admin) return const SizedBox.shrink();
    final books = p.library.catalog.books;
    return SectionList(d, switch (page) {
      Destination.admin => _overview(c),
      Destination.libraries => [
        c.link(Destination.sources, 'Kavita and local books', Icons.menu_book),
        c.link(Destination.linkLibrary, null, Icons.add),
        c.toggle('Allow reader accounts'),
        c.cycle('scan', 'Scan for changes', _frequency),
        c.link(Destination.inbox, null, Icons.download),
        c.link(Destination.match, null, Icons.link),
        c.link(Destination.enrich, null, Icons.edit_outlined),
      ],
      Destination.readers => [
        c.link(Destination.invite, null, Icons.add),
        c.heading('Robin   ·   Reader'),
        c.toggle('Can borrow books'),
        c.toggle('May use Intelligence'),
        if (p.on('May use Intelligence'))
          c.cycle('requests', 'Daily requests', ['5', '10', '20']),
        c.link(
          Destination.hidden,
          'Preview expired access',
          Icons.visibility_outlined,
        ),
        c.confirm(
          'Suspend access',
          'Robin’s books and notes will stay in place.',
          'Access suspended',
        ),
      ],
      Destination.auth => [
        c.note(
          'Keep an administrator sign-in available while testing a new method.',
        ),
        c.toggle('Allow password sign-in', 'For readers on this server'),
        c.toggle('Connect an identity provider', 'OpenID Connect'),
        if (p.on('Connect an identity provider')) ...[
          c.cycle('group', 'Default group', ['Readers', 'Guests']),
          c.link(Destination.login, 'Try a sign-in', Icons.shield_outlined),
        ],
      ],
      Destination.aiPolicy => _intelligence(c),
      Destination.homePolicy => [
        c.toggle('Feature seasonal collections'),
        c.cycle(
          'featured',
          'Featured title',
          books.take(3).map((b) => b.title).toList(),
        ),
        c.covers([p.pick('featured'), 3, 4]),
        c.link(
          Destination.personalize,
          'Preview reader controls',
          Icons.grid_view,
        ),
        c.confirm(
          'Publish selection',
          'Readers can still hide this collection.',
          'Selection published',
        ),
      ],
      Destination.registry => [
        c.link(
          Destination.plugins,
          'Manage installed extensions',
          Icons.extension_outlined,
        ),
        c.toggle('Check the community registry'),
        c.heading('Available update'),
        c.note(
          'Dictionary   ·   1.2\nMay read a selected word. No network access.',
        ),
        c.confirm(
          'Install update',
          'Applies to new lookups. The old version can be restored.',
          'Update installed',
        ),
      ],
      Destination.feedback => [
        c.quote('Robin   ·   Today', 'Could we add a shelf for short books?'),
        c.field('Reply to Robin', lines: 4),
        if (p.value('Reply to Robin').trim().isNotEmpty)
          c.confirm(
            'Send reply',
            'Share this reply with Robin only.',
            'Replied',
          ),
        c.toggle('Mark resolved'),
      ],
      Destination.jobs => _jobs(c),
      Destination.keys => [
        c.note(
          'Issue access to one app at a time. This preview never creates or displays a secret.',
        ),
        c.cycle('scopeKey', 'Access', [
          'Library titles',
          'Highlights',
          'Reading progress',
        ]),
        c.cycle('lifetime', 'Expires in', ['7 days', '30 days', '90 days']),
        c.confirm(
          'Create app key',
          'Use the selected permissions and expiry for a sample key.',
          'Sample key created',
        ),
        c.heading('Reading tracker'),
        c.confirm(
          'Revoke key',
          'The tracker will lose access. Your notes stay here.',
          'Key revoked',
        ),
      ],
      Destination.host => [
        c.heading('Server name'),
        c.field('Library name'),
        c.toggle('Allow household loans'),
        c.cycle('cache', 'Offline storage limit', ['10 GB', '25 GB', '50 GB']),
        c.toggle('Keep a recovery copy'),
        c.link(Destination.fix, null, Icons.info_outline),
      ],
      _ => throw StateError('Invalid admin destination'),
    });
  }

  static const _frequency = ['Every night', 'Hourly', 'Manually'];
  List<Widget> _overview(Controls c) => [
    Container(
      decoration: pane(radius: 18, fill: Colors.black38),
      padding: EdgeInsets.all(d.meta * 1.25),
      child: SectionList(d, [
        Row(
          children: [
            WpGlyph(Icons.check_circle_outline, size: d.meta + 6, color: gold),
            gap(10),
            Expanded(
              child: text(
                d.split || d.short ? 'Server online' : 'Reading server',
                d.meta * 1.18,
                bold: true,
              ),
            ),
          ],
        ),
        c.note('2 libraries   ·   2 readers   ·   3 devices'),
        c.meter(.38),
        c.note('38 GB of 100 GB used'),
      ]),
    ),
    c.heading('Needs attention'),
    c.link(
      Destination.jobs,
      c.profile.on('retryScan') ? 'Completed' : 'One file needs review',
      Icons.menu_book,
      'Library scan',
    ),
    c.link(
      Destination.feedback,
      c.profile.on('done:Send reply') ? 'Replied' : 'One new message',
      Icons.chat_bubble_outline,
    ),
    c.heading('Quick actions'),
    c.link(Destination.invite, null, Icons.people_outline),
    c.link(Destination.linkLibrary, null, Icons.add),
  ];
  List<Widget> _jobs(Controls c) {
    final fixed = c.profile.on('retryScan');
    return [
      ToolRow(
        d,
        'Scan library',
        () => c.profile.toggle('details'),
        subtitle: fixed ? 'Completed · 8 books' : 'Stopped at book 7 of 8',
        icon: Icons.menu_book,
      ),
      c.meter(fixed ? 1 : .875),
      if (c.profile.on('details') && !fixed)
        c.note(
          'Orchard.epub was still being copied. Wait for it to finish before retrying.',
        ),
      if (!fixed)
        c.button(
          'Retry scan',
          () => c.profile.toggle('retryScan'),
          Icons.refresh,
        ),
      c.heading('Scheduled'),
      c.toggle('Pause nightly tasks'),
      c.cycle('scan', 'Library scan', _frequency),
    ];
  }

  List<Widget> _intelligence(Controls c) => [
    c.toggle('Allow personal accounts', 'Readers choose their own connection'),
    c.toggle('Prepare books in advance', 'Uses the sample server allowance'),
    c.cycle('hours', 'Scheduled work', ['Paused', 'Nightly', 'Weekends']),
    c.heading('Activity'),
    c.note('3 completed   ·   1 refused   ·   No active requests'),
    c.meter(.3),
    ToolRow(
      d,
      'Agent services',
      () => c.profile.toggle('runtime'),
      subtitle: 'Isolated · Last check passed',
      icon: Icons.dns_outlined,
    ),
    if (c.profile.on('runtime')) ...[
      c.note(
        'Runtime ready. The last request needed a source that wasn’t approved.',
      ),
      c.cycle('updates', 'Check for updates', ['Weekly', 'Manually']),
      c.confirm(
        'Roll back version',
        'Restart the sample service with the previous version.',
        'Previous version selected',
      ),
    ],
  ];
}
