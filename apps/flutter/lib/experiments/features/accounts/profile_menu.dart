import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../library/covers.dart';
import 'profile.dart';

class ProfileMenu extends StatefulWidget {
  const ProfileMenu(this.d, {super.key});
  final Display d;
  @override
  State<ProfileMenu> createState() => _Menu();
}

class _Menu extends State<ProfileMenu> {
  bool switching = false;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final p = context.watch<Profile>();
    final h = context.read<Household>();
    final d = widget.d;
    final still = MediaQuery.disableAnimationsOf(context);
    void open(Destination page) {
      nav.back();
      nav.go(page);
    }

    return Stack(
      children: [
        Positioned.fill(
          child: ModalBarrier(
            color: Colors.black38,
            onDismiss: nav.back,
            semanticsLabel: 'Close menu',
          ),
        ),
        Positioned(
          top: d.top + (d.short ? 4 : 42),
          bottom: d.bottom + 8,
          right: d.gutter,
          left: d.gutter,
          child: Align(
            alignment: Alignment.topRight,
            child: TweenAnimationBuilder<double>(
              duration: Duration(milliseconds: still ? 0 : 210),
              curve: curve,
              tween: Tween(begin: .92, end: 1),
              builder: (_, v, child) => Transform.scale(
                scale: v,
                alignment: Alignment.topRight,
                child: child,
              ),
              child: GestureDetector(
                onVerticalDragEnd: (e) {
                  if ((e.primaryVelocity ?? 0) > 190) nav.back();
                },
                child: Container(
                  width: d.couch ? 530 : 352,
                  padding: EdgeInsets.all(d.couch ? 22 : 14),
                  decoration: pane(
                    radius: d.couch ? 40 : 30,
                    fill: const Color(0xff232325),
                  ),
                  child: SingleChildScrollView(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Padding(
                          padding: const EdgeInsets.fromLTRB(8, 6, 8, 15),
                          child: Row(
                            children: [
                              CircleAvatar(
                                radius: d.couch ? 35 : 24,
                                backgroundColor: const Color(0xff43546b),
                                child: text(p.name[0], d.meta * 1.35),
                              ),
                              gap(14),
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    text(p.name, d.meta * 1.2, bold: true),
                                    text(
                                      p.admin ? 'Administrator' : 'Reader',
                                      d.meta,
                                      color: muted,
                                    ),
                                  ],
                                ),
                              ),
                            ],
                          ),
                        ),
                        if (switching)
                          for (final person in h.members)
                            _MenuItem(
                              d,
                              person.name,
                              () {
                                nav.back();
                                h.switchTo(person);
                              },
                              first: d.couch && person == h.members.first,
                              checked: p == person,
                            )
                        else ...[
                          _MenuItem(
                            d,
                            'Switch profile',
                            () => setState(() => switching = true),
                            first: d.couch,
                            icon: Icons.people_outline,
                          ),
                          const Divider(),
                          _MenuItem(
                            d,
                            'Alerts',
                            () => open(Destination.alerts),
                            icon: Icons.notifications_outlined,
                            subtitle: p.on('Read alerts') ? null : '2',
                          ),
                          gap(5),
                          _MenuItem(
                            d,
                            'AI activity',
                            () => open(Destination.activity),
                            icon: Icons.auto_awesome_outlined,
                            subtitle: p.on('Stopped') ? null : '1 running',
                          ),
                          gap(5),
                          _MenuItem(
                            d,
                            'Settings',
                            () => open(Destination.settings),
                            icon: Icons.settings_outlined,
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }
}

class _MenuItem extends StatelessWidget {
  const _MenuItem(
    this.d,
    this.label,
    this.onTap, {
    this.first = false,
    this.checked,
    this.subtitle,
    this.icon = Icons.person_outline,
  });
  final Display d;
  final String label;
  final VoidCallback onTap;
  final bool first;
  final bool? checked;
  final String? subtitle;
  final IconData icon;
  @override
  Widget build(BuildContext context) => Press(
    label,
    onTap,
    Padding(
      padding: EdgeInsets.symmetric(
        horizontal: 10,
        vertical: d.couch ? 19 : 13,
      ),
      child: Row(
        children: [
          WpGlyph(icon, size: d.meta * 1.32),
          gap(14),
          Expanded(child: text(label, d.meta * 1.1)),
          if (subtitle != null) text(subtitle!, d.meta, color: gold),
          if (checked == true) const WpGlyph(Icons.check, color: gold),
        ],
      ),
    ),
    first: first,
    radius: 16,
  );
}
