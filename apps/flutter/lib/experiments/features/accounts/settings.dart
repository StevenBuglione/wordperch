import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../catalog/jacket.dart';
import '../../presets.dart';
import '../library/covers.dart';
import 'operations.dart';
import 'preferences.dart';
import 'profile.dart';

const sections = {
  Destination.readingPrefs: Icons.menu_book_outlined,
  Destination.appearance: Icons.grid_view,
  Destination.intelligence: Icons.auto_awesome_outlined,
  Destination.voicePrefs: Icons.graphic_eq,
  Destination.notePrefs: Icons.edit_note,
  Destination.spoilers: Icons.document_scanner_outlined,
  Destination.access: Icons.accessibility_new,
  Destination.stats: Icons.history,
  Destination.devices: Icons.devices,
  Destination.notifications: Icons.notifications_none,
  Destination.server: Icons.local_library_outlined,
  Destination.links: Icons.link,
  Destination.privacy: Icons.shield_outlined,
  Destination.identity: Icons.person_outline,
  Destination.about: Icons.info_outline,
};
const adminSections = {
  Destination.admin: Icons.dns_outlined,
  Destination.readers: Icons.people_outline,
  Destination.auth: Icons.lock_outline,
  Destination.libraries: Icons.local_library_outlined,
  Destination.homePolicy: Icons.home_outlined,
  Destination.aiPolicy: Icons.auto_awesome_outlined,
  Destination.registry: Icons.extension_outlined,
  Destination.jobs: Icons.history,
  Destination.feedback: Icons.chat_bubble_outline,
  Destination.keys: Icons.link,
  Destination.host: Icons.settings_outlined,
};
const groups = {
  Destination.stats: 'My library',
  Destination.privacy: 'Personal',
  Destination.libraries: 'Collection',
  Destination.jobs: 'Operations',
};

class Settings extends StatefulWidget {
  const Settings(this.d, this.page, {super.key});
  final Display d;
  final Destination page;
  @override
  State<Settings> createState() => _SettingsState();
}

class _SettingsState extends State<Settings> {
  bool get admin => adminSections.containsKey(widget.page);
  bool get split => widget.d.split || widget.d.short;
  late Destination current = widget.page == Destination.settings
      ? Destination.readingPrefs
      : widget.page;
  void select(Destination page) {
    if (split &&
        !(widget.d.couch && page.personal) &&
        (admin
            ? adminSections.containsKey(page)
            : sections.containsKey(page) && page != Destination.access)) {
      setState(() => current = page);
    } else {
      context.read<AppNavigation>().go(page);
    }
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    final nav = context.read<AppNavigation>();
    final profile = context.watch<Profile>();
    final index =
        !split &&
        widget.page == (admin ? Destination.admin : Destination.settings);
    final title = admin ? 'Administration' : 'Settings';
    final rail = d.couch
        ? 470.0
        : d.short
        ? 229.0
        : d.w < 1000
        ? 246.0
        : 292.0;
    final inset = d.couch
        ? 58.0
        : d.short
        ? 18.0
        : d.w < 1000
        ? 20.0
        : 38.0;
    final margin = d.couch
        ? 40.0
        : d.short
        ? 4.0
        : d.w < 1000
        ? 20.0
        : 34.0;
    final user = admin ? profile.value('Library name') : profile.name;
    final menu = admin
        ? adminSections
        : {
            if (profile.admin) Destination.admin: Icons.dns_outlined,
            ...sections,
          };
    return Stack(
      fit: StackFit.expand,
      children: [
        Light(nav.data.book, dim: .7),
        Padding(
          padding: EdgeInsets.fromLTRB(
            margin + d.side,
            d.top,
            margin + d.side,
            d.bottom,
          ),
          child: Center(
            child: ConstrainedBox(
              constraints: BoxConstraints(maxWidth: d.couch ? 1540 : 1170),
              child: Column(
                children: [
                  Row(
                    children: [
                      circle(
                        'Back',
                        Icons.chevron_left,
                        nav.back,
                        flat: true,
                        size: d.couch ? 68 : 44,
                      ),
                      Expanded(
                        child: text(
                          index || split ? title : current.label,
                          d.meta * 1.07,
                          bold: true,
                          lines: 1,
                        ),
                      ),
                      if (split || index && !admin)
                        ConstrainedBox(
                          constraints: BoxConstraints(
                            maxWidth: index ? 78 : rail * .8,
                          ),
                          child: text(user, d.meta, color: muted, lines: 1),
                        ),
                      circle(
                        'Home',
                        Icons.home_outlined,
                        () => nav.open(Scene.home),
                        flat: true,
                        size: d.couch ? 68 : 44,
                      ),
                    ],
                  ),
                  const Divider(height: 1, color: Colors.white12),
                  Expanded(
                    child: Row(
                      children: [
                        if (split || index)
                          SizedBox(
                            width: split ? rail : null,
                            child: ConstrainedBox(
                              constraints: BoxConstraints(
                                maxWidth: split
                                    ? rail
                                    : d.w - 2 * margin - 2 * d.side,
                              ),
                              child: SingleChildScrollView(
                                primary: false,
                                padding: EdgeInsets.fromLTRB(
                                  0,
                                  inset * .6,
                                  split ? inset * .48 : 0,
                                  28,
                                ),
                                child: Column(
                                  crossAxisAlignment:
                                      CrossAxisAlignment.stretch,
                                  children: [
                                    if (index && admin) ...[
                                      Operations(d, Destination.admin, select),
                                      _GroupLabel(d, title),
                                    ] else if (index)
                                      _GroupLabel(
                                        d,
                                        profile.admin
                                            ? 'Administrator'
                                            : 'Reader',
                                        accent: true,
                                      ),
                                    for (final entry in menu.entries)
                                      if (!index ||
                                          !admin ||
                                          entry.key != Destination.admin) ...[
                                        if (groups[entry.key] != null)
                                          _GroupLabel(d, groups[entry.key]!),
                                        _RailItem(
                                          d,
                                          entry.key == Destination.admin
                                              ? (admin ? 'Overview' : 'Admin')
                                              : entry.key.label,
                                          entry.value,
                                          () => select(entry.key),
                                          active: split && entry.key == current,
                                          arrow:
                                              index ||
                                              entry.key == Destination.admin &&
                                                  !admin,
                                          first: index
                                              ? entry.key == menu.keys.first
                                              : entry.key == current,
                                        ),
                                      ],
                                  ],
                                ),
                              ),
                            ),
                          ),
                        if (split)
                          const VerticalDivider(
                            width: 1,
                            color: Colors.white12,
                          ),
                        if (!index)
                          Expanded(
                            child: SingleChildScrollView(
                              primary: false,
                              key: ValueKey(current),
                              padding: EdgeInsets.fromLTRB(
                                split ? inset : 0,
                                inset,
                                0,
                                inset * 2,
                              ),
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.stretch,
                                children: [
                                  if (split) ...[
                                    text(
                                      current == Destination.admin
                                          ? 'Overview'
                                          : current.label,
                                      d.couch
                                          ? 56
                                          : d.short
                                          ? 28
                                          : 36,
                                      book: true,
                                      height: 1.14,
                                    ),
                                    gap(21),
                                  ],
                                  if (admin)
                                    Operations(d, current, select)
                                  else
                                    Preferences(d, current, select),
                                ],
                              ),
                            ),
                          ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }
}

class _RailItem extends StatelessWidget {
  const _RailItem(
    this.d,
    this.title,
    this.icon,
    this.run, {
    required this.active,
    required this.first,
    required this.arrow,
  });
  final Display d;
  final String title;
  final IconData icon;
  final VoidCallback run;
  final bool active, first, arrow;
  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.only(bottom: d.couch ? 10 : 4),
    child: Semantics(
      selected: active,
      child: Press(
        title,
        run,
        Container(
          constraints: BoxConstraints(
            minHeight: d.couch
                ? 78
                : arrow
                ? 56
                : 48,
          ),
          padding: EdgeInsets.symmetric(
            horizontal: d.couch ? 22 : 13,
            vertical: 9,
          ),
          decoration: BoxDecoration(
            color: active ? Colors.white12 : Colors.transparent,
            borderRadius: BorderRadius.circular(16),
          ),
          child: Row(
            children: [
              WpGlyph(
                icon,
                size: d.couch ? 32 : 20,
                color: active ? gold : muted,
              ),
              gap(d.couch ? 20 : 13),
              Expanded(
                child: text(
                  title,
                  d.couch
                      ? 27
                      : d.w < 1000
                      ? 16
                      : 17,
                  bold: active,
                ),
              ),
              if (arrow)
                WpGlyph(Icons.chevron_right, size: d.meta, color: muted),
            ],
          ),
        ),
        radius: 16,
        first: d.couch && first,
      ),
    ),
  );
}

class _GroupLabel extends StatelessWidget {
  const _GroupLabel(this.d, this.label, {this.accent = false});
  final Display d;
  final String label;
  final bool accent;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(14, 14, 0, 10),
    child: text(label, d.meta, color: accent ? gold : muted),
  );
}

class SectionList extends StatelessWidget {
  const SectionList(this.d, this.items, {super.key});
  final Display d;
  final List<Widget> items;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      for (final item in items) ...[item, gap(d.couch ? 14 : 10)],
    ],
  );
}
