import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../app/tool_page.dart';
import '../library/covers.dart';
import 'connections.dart';
import 'onboarding.dart';
import 'profile.dart';
import 'profile_menu.dart';
import 'settings.dart';
import 'sharing.dart';

const accountAreas = {
  Area.manage,
  Area.personal,
  Area.operations,
  Area.account,
};
final accountRoutes = Destination.values
    .where((p) => accountAreas.contains(p.area))
    .toSet();

class AccountScreen extends StatelessWidget {
  const AccountScreen(this.d, this.page, {super.key});
  final Display d;
  final Destination page;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    final p = c.profile;
    return switch (page) {
      Destination.profile => ProfileMenu(d),
      Destination.alerts => ToolPage(
        d,
        'Alerts',
        'While you were away',
        'Recent updates for ${p.name}',
        icon: Icons.notifications_none,
        controls: [
          c.link(
            Destination.endPage,
            'The River Gate · Chapter 7',
            Icons.history,
            'Your recap is ready',
          ),
          c.link(
            Destination.due,
            'From your notebook',
            Icons.edit_note,
            'A card is due',
          ),
          if (p.on('Read alerts'))
            c.note('All caught up')
          else
            c.button('Mark all read', () => p.toggle('Read alerts')),
        ],
      ),
      Destination.access => ToolPage(
        d,
        'Accessibility',
        'Reading comfort',
        'Language and accessibility options for review.',
        icon: Icons.accessibility_new,
        controls: [
          c.cycle('locale', 'Language sample', [
            'English',
            'Español',
            'العربية',
          ]),
          c.heading(
            ['Continue reading', 'Continuar leyendo', 'متابعة القراءة'][p.pick(
              'locale',
            )],
          ),
          c.toggle('Larger type', 'Reader text'),
          c.toggle('Reduce motion', 'Use simpler transitions'),
          c.toggle('Image descriptions'),
          c.link(Destination.display, null, Icons.text_fields),
        ],
      ),
      Destination.plugins => ToolPage(
        d,
        'Extensions',
        'Reading services',
        'Choose which extensions appear in this example.',
        icon: Icons.extension_outlined,
        controls: [
          c.toggle('Narration', 'Voices for Listen'),
          c.toggle('Music', 'Soundtracks for each chapter'),
          c.toggle('Dictionary', 'Local word lookup'),
          c.toggle('Practice', 'Extra question formats'),
          c.link(Destination.sound, null, Icons.headphones_outlined),
          c.link(Destination.sources, null, Icons.menu_book),
        ],
      ),
      final dest when accountPages.contains(dest) => Connections(d, page),
      final dest when setupPages.contains(dest) => Onboarding(d, page),
      final dest when sharingPages.contains(dest) => Sharing(d, page),
      Destination.settings || Destination.admin => Settings(d, page),
      final dest
          when dest.area == Area.personal || dest.area == Area.operations =>
        Settings(d, page),
      _ => throw StateError('Unknown account destination $page'),
    };
  }
}

class PrivateHandoff extends StatelessWidget {
  const PrivateHandoff(this.d, this.page, {super.key});
  final Display d;
  final Destination page;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final denied = page.requiresAdmin && !context.read<Profile>().admin;
    return Scaffold(
      body: Center(
        child: SingleChildScrollView(
          padding: EdgeInsets.all(d.gutter),
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: d.couch ? 1050 : 600),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                WpGlyph(
                  denied ? Icons.lock_outline : Icons.smartphone,
                  size: d.couch ? 66 : 44,
                  color: gold,
                ),
                gap(26),
                text(page.label, d.meta, color: gold),
                gap(8),
                text(
                  denied
                      ? 'Administrator access required'
                      : 'Continue on your phone',
                  d.titleSize,
                  book: true,
                ),
                gap(20),
                text(
                  denied
                      ? 'Ask the owner of your library for help.'
                      : 'Your private details stay on your phone. You can keep reading here.',
                  d.meta,
                  height: 1.45,
                  color: muted,
                ),
                gap(34),
                action(
                  'Back to the book',
                  Icons.chevron_left,
                  nav.back,
                  primary: true,
                  tv: d.couch,
                  first: true,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
