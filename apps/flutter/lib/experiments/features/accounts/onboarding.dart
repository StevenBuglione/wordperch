import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/tool_page.dart';
import '../../presets.dart';
import 'preferences.dart' show leaveActions;
import 'profile.dart';

const setupPages = {
  Destination.welcome,
  Destination.join,
  Destination.claim,
  Destination.login,
  Destination.linkLibrary,
  Destination.invite,
  Destination.pairDevice,
  Destination.family,
  Destination.fix,
  Destination.depart,
};

class Onboarding extends StatelessWidget {
  const Onboarding(this.d, this.step, {super.key});
  final Display d;
  final Destination step;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    final p = c.profile;
    final link = c.link;
    final home = context.read<Household>();
    final paired = p.on('paired');
    final leave = leaveActions[p.pick('leave')];
    return switch (step) {
      Destination.welcome => ToolPage(
        d,
        'Welcome',
        'Make a little time for reading.',
        'Start with a sample or bring your own library.',
        lead: c.covers([0, 3, 2]),
        controls: [
          link(
            Destination.join,
            'Sign in or set up a server',
            Icons.dns_outlined,
          ),
          c.button(
            'Explore sample books',
            () => c.nav.open(Scene.home),
            Icons.menu_book,
          ),
          link(
            Destination.sources,
            'Kavita, local folders and imports',
            Icons.local_library_outlined,
            'Connect a library',
          ),
          link(Destination.family, 'Continue on another display', Icons.tv),
          link(Destination.fix, 'Connection help', Icons.info_outline),
        ],
      ),
      Destination.join => ToolPage(
        d,
        'Welcome',
        'Find your library',
        'Choose the reading server you recognize.',
        icon: Icons.dns_outlined,
        controls: [
          link(
            Destination.login,
            'Found nearby',
            Icons.menu_book,
            p.value('Library name'),
          ),
          link(Destination.pairDevice, 'Use a phone to sign in', Icons.tv),
          if (p.admin)
            link(
              Destination.claim,
              'Set up this server for the first time',
              Icons.add,
            ),
          link(Destination.fix, 'Server missing?', Icons.info_outline),
        ],
      ),
      Destination.claim => ToolPage(
        d,
        'Setup',
        'Make this library yours',
        'This example uses a one-time code from the server owner.',
        icon: Icons.lock_outline,
        controls: [
          c.field('Library name'),
          ToolRow(
            d,
            'Where is my code?',
            () => p.toggle('ownerHelp'),
            icon: Icons.info_outline,
          ),
          if (p.on('ownerHelp'))
            c.note(
              'Open the server’s setup page on the device where you installed it. If you don’t manage it, ask the owner for an invitation.',
            ),
          c.button('Use sample code', () => c.nav.go(Destination.linkLibrary)),
          link(Destination.fix, 'I lost access'),
        ],
      ),
      Destination.login => ToolPage(
        d,
        'Sign in',
        p.value('Library name'),
        'Sample profiles only. No passwords are collected.',
        icon: Icons.person_outline,
        controls: [
          for (final m in home.members)
            ToolRow(
              d,
              m.name,
              () {
                c.nav.open(Scene.home);
                home.switchTo(m);
              },
              subtitle: m.admin ? 'Administrator' : 'Reader',
              icon: Icons.person_outline,
            ),
          link(
            Destination.pairDevice,
            'Sample sign-in',
            Icons.shield_outlined,
            'Continue with an identity provider',
          ),
          link(Destination.join, 'Choose another server'),
        ],
      ),
      Destination.linkLibrary => ToolPage(
        d,
        'Add library',
        'Bring your books',
        'Only the collections you choose appear on Home.',
        icon: Icons.local_library_outlined,
        controls: [
          c.cycle('source', 'Source', [
            'Kavita',
            'Watched folder',
            'Upload',
            'Another reading app',
          ]),
          if (p.pick('source') == 0) ...[
            c.toggle('Include audiobooks', '2 titles'),
            c.covers([0, 3, 2]),
            c.button(
              'Connect sample library',
              () => c.nav.go(Destination.sources),
            ),
          ] else
            link(Destination.inbox, 'Preview the import', Icons.download),
          if (p.admin)
            link(
              Destination.invite,
              'Invite another reader',
              Icons.people_outline,
            ),
          link(Destination.empty, 'Preview an empty collection'),
        ],
      ),
      Destination.invite => ToolPage(
        d,
        'Household',
        'Invite a reader',
        'Robin gets a separate profile. Your notes remain private.',
        icon: Icons.people_outline,
        controls: [
          c.toggle('Share the home library', p.library.current.title),
          c.toggle('Allow borrowing'),
          c.confirm(
            'Create invitation',
            'The invitation can be used once.',
            'Invitation ready',
          ),
          if (p.on('done:Create invitation')) ...[
            c.quote('Sample code   ·   Valid for 10 minutes', 'MOSS  82'),
            link(
              Destination.login,
              'Preview Robin’s sign-in',
              Icons.person_outline,
            ),
          ],
        ],
      ),
      Destination.family => ToolPage(
        d,
        'Household',
        'Who’s reading?',
        'Reading activity, drafts and permissions are separate.',
        icon: Icons.people_outline,
        controls: [
          for (final m in home.members)
            ToolRow(
              d,
              '${m.name} · ${m.admin ? "Administrator" : "Reader"}',
              () => home.switchTo(m),
              checked: m == p,
            ),
          c.heading('Displays'),
          c.toggle('Living room TV', 'Review before sharing a session'),
          link(Destination.approval, 'Approve one action', Icons.smartphone),
          if (p.admin) link(Destination.invite, null, Icons.add),
          link(Destination.pairDevice, null, Icons.tv),
          link(Destination.loan, 'Books shared with you', Icons.share_outlined),
        ],
      ),
      Destination.pairDevice => ToolPage(
        d,
        'Devices',
        paired ? 'Connected' : 'Link this display',
        paired
            ? 'Only this fictional session is linked.'
            : 'Match the code on your own device before approving.',
        icon: Icons.smartphone,
        controls: [
          if (!paired) ...[
            c.quote('Sample code', 'MAP  742'),
            c.button(
              'Simulate approval',
              () => p.toggle('paired'),
              Icons.shield_outlined,
            ),
            c.cancel(),
          ] else ...[
            c.button('Done', () => c.nav.open(Scene.home)),
            ToolRow(d, 'Unpair display', () => p.toggle('paired')),
          ],
        ],
      ),
      Destination.fix => ToolPage(
        d,
        'Connection help',
        'Library unavailable',
        'Your downloaded books are still here. Reading progress is kept on this device.',
        icon: Icons.cloud_off,
        controls: [
          c.button('Retry', () => c.nav.go(Destination.sources), Icons.refresh),
          link(Destination.page, null, Icons.menu_book, 'Open downloaded book'),
          link(Destination.syncPage, 'Review offline copies'),
          link(Destination.join),
          link(Destination.welcome),
        ],
      ),
      Destination.depart => ToolPage(
        d,
        'Account',
        leave,
        'Check what stays on this device before continuing.',
        icon: Icons.shield_outlined,
        controls: [
          c.note(
            p.pick('leave') == 2
                ? 'This would remove your private notes, history and settings. Shared books would remain.'
                : 'Downloaded files would be removed from this device. Saved notes stay on the server.',
          ),
          if (p.linked.isNotEmpty)
            link(Destination.accounts, 'Review connected accounts', Icons.link),
          link(Destination.transfer, 'Keep a copy first', Icons.download),
          c.confirm(
            leave,
            'This is a rehearsal. No data or access will change.',
            'Preview complete',
            () => c.nav.go(
              p.pick('leave') == 1 ? Destination.join : Destination.login,
            ),
          ),
          c.cancel(),
        ],
      ),
      _ => throw StateError('Unknown setup step'),
    };
  }
}
