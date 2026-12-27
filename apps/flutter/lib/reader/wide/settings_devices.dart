import 'package:material_ui/material_ui.dart';

import '../../data/devices.dart';
import '../../domain/device_groups.dart';
import '../../kit.dart';
import '../../ui/wp_symbol.dart';
import '../devices/words.dart';
import '../i18n/language.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/pane.dart';
import '../settings/phone_disclosure.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';

typedef DeviceSteps = ({
  ValueChanged<SignedInDevice> open,
  VoidCallback connectPhone,
  VoidCallback connectTv,
  ValueChanged<List<SignedInDevice>> leaveUnused,
  VoidCallback leaveOthers,
});

class WideDevices extends StatelessWidget {
  const WideDevices(this.found, this.steps, {required this.busy, super.key});
  final DeviceGroups found;
  final DeviceSteps steps;
  final bool busy;

  static const _least = 236.0, _apart = 16.0;

  VoidCallback? _unlessBusy(VoidCallback run) => busy ? null : run;

  Widget _grid(List<Widget> cards) => LayoutBuilder(
    builder: (context, box) {
      final letters = MediaQuery.textScalerOf(context).scale(17) / 17;
      final across = ((box.maxWidth + _apart) / (_least * letters + _apart))
          .floor()
          .clamp(1, 4);
      return Column(
        spacing: _apart,
        children: [
          for (var i = 0; i < cards.length; i += across)
            IntrinsicHeight(
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: _apart,
                children: [
                  for (var at = i; at < i + across; at++)
                    Expanded(
                      child: at < cards.length
                          ? cards[at]
                          : const SizedBox.shrink(),
                    ),
                ],
              ),
            ),
        ],
      );
    },
  );

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final others = [
      ...found.handhelds,
      ...found.tvs,
      ...found.browsers,
      ...found.unknown,
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (found.here case final here?) ...[
          _Here(here, _unlessBusy(() => steps.open(here))),
          gap(16),
        ],
        _grid([
          for (final device in others)
            _DeviceCard(device, _unlessBusy(() => steps.open(device))),
          _AddCard(
            w.devicesConnectPhone,
            SignedInDeviceKind.phone,
            _unlessBusy(steps.connectPhone),
          ),
          _AddCard(
            w.clientConnectTV,
            SignedInDeviceKind.tv,
            _unlessBusy(steps.connectTv),
          ),
        ]),
        gap(28),
        PaneColumns(
          [
            if (found.unused.isNotEmpty)
              PhoneDisclosure(
                w.devicesUnused,
                key: const ValueKey('devices.unused'),
                value: '${found.unused.length}',
                leading: const PlainTile(WpSymbol.clock, Color(0xff787880)),
                indent: 62,
                footer: w.devicesUnusedNote,
                [
                  for (final device in found.unused)
                    PhoneRow(
                      deviceTitle(w, device.name_, device.kind),
                      subtitle: deviceActivity(context, device.lastActiveAt),
                      leading: PlainTile(
                        _symbol(device.kind),
                        const Color(0xff787880),
                      ),
                      onTap: _unlessBusy(() => steps.open(device)),
                    ),
                  if (found.unused.length > 1)
                    SettingsLine(
                      w.devicesUnusedSignOut,
                      action: true,
                      danger: true,
                      open: _unlessBusy(() => steps.leaveUnused(found.unused)),
                    ),
                ],
              ),
          ],
          [
            if (!found.alone)
              SettingsGroup([
                SettingsLine(
                  w.devicesSignOutOthers,
                  action: true,
                  danger: true,
                  open: _unlessBusy(steps.leaveOthers),
                ),
              ], footer: w.devicesSignOutOthersNote),
          ],
        ),
      ],
    );
  }
}

WpSymbol _symbol(SignedInDeviceKind kind) => switch (kind) {
  SignedInDeviceKind.phone => WpSymbol.phone,
  SignedInDeviceKind.tablet => WpSymbol.tablet,
  SignedInDeviceKind.tv => WpSymbol.tv,
  SignedInDeviceKind.browser => WpSymbol.globe,
  SignedInDeviceKind.unknown => WpSymbol.devices,
};

String _lately(BuildContext context, SignedInDevice device) =>
    switch (device.reading) {
      final book? => context.words.devicesReading(book),
      null when device.current => context.words.devicesActiveNow,
      null => deviceActivity(context, device.lastActiveAt),
    };

class _Here extends StatelessWidget {
  const _Here(this.device, this.open);
  final SignedInDevice device;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final name = deviceTitle(w, device.name_, device.kind);
    return _Card(
      '$name, ${w.devicesThisDevice}, ${_lately(context, device)}',
      open,
      Row(
        spacing: 24,
        children: [
          DevicePicture(
            device.kind,
            lit: true,
            reading: device.reading != null,
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 3,
              children: [
                text(w.devicesThisDevice, 15, color: muted, tracking: -.15),
                text(name, 22, bold: true, tracking: -.4),
                Row(
                  spacing: 7,
                  children: [
                    const _Awake(),
                    Flexible(
                      child: text(
                        _lately(context, device),
                        15,
                        color: muted,
                        tracking: -.15,
                      ),
                    ),
                  ],
                ),
              ],
            ),
          ),
          if (open != null) const ListArrow(),
        ],
      ),
    );
  }
}

class _Awake extends StatelessWidget {
  const _Awake();

  @override
  Widget build(BuildContext context) => Container(
    width: 8,
    height: 8,
    decoration: const BoxDecoration(
      shape: BoxShape.circle,
      color: Color(0xff30d158),
    ),
  );
}

class _DeviceCard extends StatelessWidget {
  const _DeviceCard(this.device, this.open);
  final SignedInDevice device;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final name = deviceTitle(w, device.name_, device.kind);
    final kind = deviceKind(w, device.kind);
    final lately = _lately(context, device);
    final about = kind == name ? lately : '$kind · $lately';
    return _Card(
      '$name, $about',
      open,
      Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 16,
        children: [
          DevicePicture(
            device.kind,
            lit: device.reading != null || lately == w.devicesActiveNow,
            reading: device.reading != null,
          ),
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 2,
            children: [
              text(name, 17, weight: FontWeight.w600, tracking: -.3),
              text(about, 15, color: muted, tracking: -.15),
            ],
          ),
        ],
      ),
    );
  }
}

class _AddCard extends StatelessWidget {
  const _AddCard(this.title, this.kind, this.open);
  final String title;
  final SignedInDeviceKind kind;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) => _Card(
    title,
    open,
    quiet: true,
    Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisAlignment: MainAxisAlignment.spaceBetween,
      spacing: 16,
      children: [
        DevicePicture(kind, adding: true),
        text(
          title,
          17,
          weight: FontWeight.w600,
          tracking: -.3,
          color: Tones.of(context).accent,
        ),
      ],
    ),
  );
}

class _Card extends StatelessWidget {
  const _Card(this.name, this.open, this.child, {this.quiet = false});
  final String name;
  final VoidCallback? open;
  final Widget child;
  final bool quiet;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final shape = RoundedSuperellipseBorder(
      borderRadius: const BorderRadius.all(Radius.circular(24)),
      side: quiet
          ? BorderSide(color: tones.ink.withValues(alpha: .18), width: 1.2)
          : BorderSide.none,
    );
    final shown = Material(
      color: quiet ? Colors.transparent : preferenceSurface(context),
      shape: shape,
      clipBehavior: Clip.antiAlias,
      child: Padding(padding: const EdgeInsets.all(20), child: child),
    );
    return switch (open) {
      final act? => Press(name, act, shown, radius: 24, grow: false),
      null => shown,
    };
  }
}

class DevicePicture extends StatelessWidget {
  const DevicePicture(
    this.kind, {
    this.lit = false,
    this.reading = false,
    this.adding = false,
    super.key,
  });
  final SignedInDeviceKind kind;
  final bool lit, reading, adding;

  static Size sizeOf(SignedInDeviceKind kind) => switch (kind) {
    SignedInDeviceKind.phone => const Size(34, 64),
    SignedInDeviceKind.tablet => const Size(50, 64),
    SignedInDeviceKind.tv => const Size(96, 64),
    SignedInDeviceKind.browser => const Size(88, 64),
    SignedInDeviceKind.unknown => const Size(64, 64),
  };

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: CustomPaint(
      size: sizeOf(kind),
      painter: _DevicePainter(
        kind,
        Tones.of(context),
        lit: lit,
        reading: reading,
        adding: adding,
      ),
    ),
  );
}

class _DevicePainter extends CustomPainter {
  const _DevicePainter(
    this.kind,
    this.tones, {
    required this.lit,
    required this.reading,
    required this.adding,
  });
  final SignedInDeviceKind kind;
  final Tones tones;
  final bool lit, reading, adding;

  static const _sky = [Color(0xff2f6fb3), Color(0xff7fb2d8), Color(0xfff0b56a)];
  static const _asleep = [Color(0xff3a3f4a), Color(0xff262a33)];

  @override
  void paint(Canvas canvas, Size size) {
    final tv = kind == SignedInDeviceKind.tv;
    final browser = kind == SignedInDeviceKind.browser;
    final body = Rect.fromLTWH(0, 0, size.width, size.height - (tv ? 8 : 0));
    final corner = switch (kind) {
      SignedInDeviceKind.phone => 9.0,
      SignedInDeviceKind.tv => 5.0,
      _ => 8.0,
    };
    final line = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2
      ..strokeCap = StrokeCap.round
      ..color = adding ? tones.accent : tones.ink.withValues(alpha: .62);
    if (tv) {
      canvas.drawLine(
        Offset(size.width * .32, size.height - 1),
        Offset(size.width * .68, size.height - 1),
        line,
      );
    }
    final frame = RRect.fromRectAndRadius(
      body.deflate(1),
      Radius.circular(corner),
    );
    if (adding) {
      canvas.drawRRect(frame, line);
      final middle = body.center;
      for (final arm in const [Offset(7, 0), Offset(0, 7)]) {
        canvas.drawLine(middle - arm, middle + arm, line);
      }
      return;
    }
    final glass = body.deflate(3.5);
    final screen = browser
        ? Rect.fromLTRB(glass.left, glass.top + 9, glass.right, glass.bottom)
        : glass;
    canvas
      ..save()
      ..clipRRect(
        RRect.fromRectAndRadius(glass, Radius.circular(corner - 2.5)),
      );
    if (browser) {
      canvas.drawRect(glass, Paint()..color = tones.ink.withValues(alpha: .22));
      for (var i = 0; i < 3; i++) {
        canvas.drawCircle(
          Offset(glass.left + 5 + i * 5, glass.top + 4.5),
          1.4,
          Paint()..color = tones.ink.withValues(alpha: .6),
        );
      }
    }
    if (reading) {
      _page(canvas, screen);
    } else {
      canvas.drawRect(
        screen,
        Paint()
          ..shader = LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: lit ? _sky : _asleep,
          ).createShader(screen),
      );
    }
    canvas
      ..restore()
      ..drawRRect(frame, line);
  }

  void _page(Canvas canvas, Rect screen) {
    canvas.drawRect(screen, Paint()..color = const Color(0xfff6f0e4));
    final words = Paint()
      ..color = const Color(0xff8d8373)
      ..strokeWidth = 1.6
      ..strokeCap = StrokeCap.round;
    final side = screen.width * .16;
    var at = screen.top + 9;
    for (var i = 0; at < screen.bottom - 5; i++, at += 5.5) {
      canvas.drawLine(
        Offset(screen.left + side, at),
        Offset(screen.right - side * (i % 4 == 3 ? 2.4 : 1), at),
        words,
      );
    }
  }

  @override
  bool shouldRepaint(_DevicePainter old) =>
      old.kind != kind ||
      old.tones != tones ||
      old.lit != lit ||
      old.reading != reading ||
      old.adding != adding;
}
