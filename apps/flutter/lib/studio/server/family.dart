import 'package:material_ui/material_ui.dart';

import '../../approval/provider_mark.dart';
import '../../kit.dart';
import '../../reader/perch/look.dart';
import '../../reader/perch/shapes.dart';
import '../../reader/settings/phone_switch.dart';
import '../../ui/wp_glyph.dart';
import 'director.dart';
import 'facts.dart';
import 'home_card.dart';
import 'ledge.dart';
import 'live_tile.dart';
import 'settings_list.dart';
import 'settings_shell.dart';
import 'words.dart';

class PeoplePage extends StatelessWidget {
  const PeoplePage(this.facts, {super.key});
  final HomeFacts facts;

  @override
  Widget build(BuildContext context) {
    final dark = perchPalette(context).dark;
    return ServerShell('People', [
      LedgeCard(
        facts,
        art: PeopleOnLine(dark, facts.people.length, facts.invited.length),
        picture: 'A bird for each person, and an egg for the invitation.',
        words: CardWords(
          counted(facts.people.length, 'person', 'people'),
          facts.invited.isEmpty
              ? 'Invite someone to read with you.'
              : '${facts.invited.first} hasn’t used their invitation yet.',
        ),
      ),
      SettingsGroup([
        SettingsLine(
          'Messages from readers',
          leading: const LiveTile(ServerPlace.messages),
          badge: 1,
          open: () {},
        ),
        SettingsLine(
          'Devices that open Your server',
          value: '2',
          leading: const LiveTile(ServerPlace.devices),
          open: () {},
        ),
      ]),
      SettingsGroup([
        _Action('Invite someone', Icons.person_add_alt_1_outlined, () {}),
      ]),
      SettingsGroup(title: 'Readers', indent: 18 + 36 + 13, [
        for (final (i, name) in facts.people.indexed)
          SettingsLine(
            name,
            value: i == 0 ? 'Admin' : null,
            leading: _Reader(i),
            open: () {},
          ),
        for (final name in facts.invited)
          SettingsLine(
            name,
            value: 'Invited',
            leading: const _Reader(-1),
            open: () {},
          ),
      ]),
    ]);
  }
}

class BackupsPage extends StatelessWidget {
  const BackupsPage(this.facts, {super.key});
  final HomeFacts facts;

  static const _days = ['M', 'T', 'W', 'T', 'F', 'S', 'S'];
  static const _saved = [
    'Last night',
    'Thursday night',
    'Wednesday night',
    'Tuesday night',
  ];

  bool get _missed => facts.nights.last == Night.missed;

  CardWords get _words => switch (facts.nights.last) {
    Night.missed => const CardWords(
      'The last backup didn’t finish',
      'Your last good one is from Thursday night.',
    ),
    Night.before => const CardWords(
      'No backup yet',
      'The first one is tonight.',
    ),
    Night.kept => const CardWords(
      'Backed up last night',
      'At 3:10. The next one is tonight.',
    ),
  };

  @override
  Widget build(BuildContext context) {
    final dark = perchPalette(context).dark;
    final tonight = facts.now.weekday - 1;
    return ServerShell('Backups', [
      LedgeCard(
        facts,
        art: NightsKept(dark, facts.nights),
        scale: 2,
        under: [
          for (var i = -facts.nights.length; i <= 0; i++)
            _days[(tonight + i) % 7],
        ],
        picture: switch (facts.nights.last) {
          Night.missed => 'Last night is missing from this week’s backups.',
          Night.before => 'No nights have a backup yet.',
          Night.kept => 'Each of the last seven nights has a backup.',
        },
        words: _words,
      ),
      SettingsGroup(
        footer:
            'Your server backs itself up every night. It keeps the last seven, '
            'and one from each of the four weeks before.',
        [_Action('Back up now', Icons.cloud_upload_outlined, () {})],
      ),
      SettingsGroup(title: 'Copies elsewhere', [
        SettingsLine(
          'Copy backups to storage',
          value: 'Off',
          leading: const LiveTile(ServerPlace.storage),
          open: () {},
        ),
        SettingsLine(
          'Restore from storage',
          leading: const LiveTile(ServerPlace.restore),
          open: () {},
        ),
      ]),
      if (facts.backedUp)
        SettingsGroup(title: 'On your server', indent: 20, [
          for (final (i, night) in _saved.indexed)
            if (i > 0 || !_missed)
              SettingsLine(night, value: '${214 - i} MB', open: () {}),
        ]),
    ]);
  }
}

class UpdatesPage extends StatefulWidget {
  const UpdatesPage(this.facts, {this.back, super.key});
  final HomeFacts facts;
  final VoidCallback? back;

  static const news = [
    'Your notes find their book again after you move a library.',
    'Listening picks up at the same sentence on every device.',
    'Large books open sooner.',
  ];

  @override
  State<UpdatesPage> createState() => _UpdatesPageState();
}

class _UpdatesPageState extends State<UpdatesPage>
    with SingleTickerProviderStateMixin {
  late final _bird = HomeDirector(clock: this, state: widget.facts.state)
    ..open(still: true, arrives: false);
  bool _alone = true;

  @override
  void dispose() {
    _bird.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final facts = widget.facts, newer = facts.newer;
    return ServerShell('Updates', back: widget.back, [
      SceneCard(
        _bird,
        facts,
        picture: birdWords(facts),
        words: newer == null
            ? CardWords('Up to date', 'WordPerch ${facts.version}')
            : CardWords(
                'WordPerch $newer',
                _alone
                    ? 'Your server updates by itself tonight, or you can '
                          'update now.'
                    : 'Your server is fine as it is. Update when it suits '
                          'you.',
                action: 'Update now',
              ),
      ),
      if (newer != null)
        SettingsGroup(title: 'What’s new', indent: 20, [
          for (final line in UpdatesPage.news) SettingsLine(line),
          SettingsLine('Read more', action: true, open: () {}),
        ]),
      SettingsGroup(
        footer:
            'At night, while nobody is reading, listening or on a call. It '
            'makes a backup first.',
        [
          SettingsLine(
            'Update automatically',
            leading: const LiveTile(ServerPlace.automatic),
            trailing: PhoneSwitch(_alone, (on) => setState(() => _alone = on)),
          ),
        ],
      ),
      SettingsGroup([
        SettingsLine(
          'Go back to an earlier version',
          leading: const LiveTile(ServerPlace.restore),
          open: () {},
        ),
      ]),
    ]);
  }
}

class PluginsPage extends StatelessWidget {
  const PluginsPage(this.facts, {super.key});
  final HomeFacts facts;

  @override
  Widget build(BuildContext context) {
    final dark = perchPalette(context).dark;
    Widget offer(String name, String detail, Widget mark) => SettingsLine(
      name,
      detail: detail,
      leading: mark,
      trailing: const _Get(),
    );
    return ServerShell('Plugins', [
      if (facts.gifts.isNotEmpty)
        LedgeCard(
          facts,
          art: GiftsKept(dark, facts.gifts),
          scale: 2,
          picture: 'A lantern, a bell and a gramophone.',
          words: CardWords(
            pluginWords(facts),
            'Someone to ask, a voice and music.',
          ),
        ),
      if (facts.gifts.isNotEmpty)
        SettingsGroup([
          SettingsLine(
            'Plugin updates',
            value: 'Up to date',
            leading: const LiveTile(ServerPlace.updates),
            open: () {},
          ),
        ]),
      if (facts.gifts.isNotEmpty)
        SettingsGroup(title: 'Installed', [
          SettingsLine(
            'ChatGPT',
            leading: const _Mark(ProviderMark.openai),
            open: () {},
          ),
          SettingsLine(
            'Your own voice service',
            leading: const LiveTile(ServerPlace.voice),
            open: () {},
          ),
          SettingsLine(
            'Music folders',
            leading: const LiveTile(ServerPlace.music),
            open: () {},
          ),
        ]),
      SettingsGroup(
        title: 'More to add',
        footer:
            'To add one from a file or another source, open Advanced, then '
            'Custom plugins.',
        [
          offer(
            'Claude',
            'Ask about your books',
            const _Mark(ProviderMark.claude),
          ),
          offer(
            'Kavita',
            'Books from a Kavita library',
            const LiveTile(ServerPlace.libraries),
          ),
        ],
      ),
    ]);
  }
}

class _Action extends StatelessWidget {
  const _Action(this.title, this.icon, this.run);
  final String title;
  final IconData icon;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => SettingsLine(
    title,
    action: true,
    open: run,
    leading: SizedBox(
      width: ListMeasure.tile,
      child: WpGlyph(icon, size: 24, color: Tones.of(context).accent),
    ),
  );
}

class _Get extends StatelessWidget {
  const _Get();

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Press(
      'Get',
      () {},
      SizedBox(
        height: 44,
        child: Center(
          widthFactor: 1,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 17, vertical: 5),
            decoration: BoxDecoration(
              color: tones.ink.withValues(alpha: .1),
              borderRadius: BorderRadius.circular(20),
            ),
            child: Text(
              'Get',
              style: type(15, weight: FontWeight.w600, color: tones.accent),
            ),
          ),
        ),
      ),
    );
  }
}

class _Mark extends StatelessWidget {
  const _Mark(this.mark);
  final ProviderMark mark;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: CustomPaint(
      painter: const _Plain(Color(0xff3a3a3c)),
      child: SizedBox.square(
        dimension: ListMeasure.tile,
        child: Center(
          child: DefaultTextStyle(
            style: const TextStyle(color: Colors.white),
            child: mark.glyph(18, tinted: true),
          ),
        ),
      ),
    ),
  );
}

class _Plain extends CustomPainter {
  const _Plain(this.color);
  final Color color;

  @override
  void paint(Canvas canvas, Size size) => paintTile(canvas, size, color);

  @override
  bool shouldRepaint(_Plain old) => old.color != color;
}

class _Reader extends StatelessWidget {
  const _Reader(this.index);
  final int index;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: Padding(
      padding: const EdgeInsets.symmetric(vertical: 8),
      child: CustomPaint(
        size: const Size.square(36),
        painter: _ReaderPainter(index, dark: perchPalette(context).dark),
      ),
    ),
  );
}

class _ReaderPainter extends CustomPainter {
  const _ReaderPainter(this.index, {required this.dark});
  final int index;
  final bool dark;

  @override
  void paint(Canvas canvas, Size size) {
    final color = index < 0
        ? const Color(0xff7fb0b1)
        : feather(index, dark: dark);
    canvas.drawCircle(
      size.center(Offset.zero),
      size.width / 2,
      Paint()..color = color.withValues(alpha: dark ? .24 : .17),
    );
    if (index < 0) {
      canvas
        ..save()
        ..translate(size.width / 2, size.height * .79);
      paintEgg(canvas);
      canvas.restore();
      return;
    }
    canvas
      ..save()
      ..translate(size.width / 2, size.height / 2)
      ..scale(.05)
      ..translate(-530, -512)
      ..drawPath(birdShape, Paint()..color = color)
      ..restore();
  }

  @override
  bool shouldRepaint(_ReaderPainter old) =>
      old.index != index || old.dark != dark;
}
