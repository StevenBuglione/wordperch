import 'package:material_ui/material_ui.dart';

import '../../ui/actions.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/surfaces.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import 'director.dart';
import 'ghost.dart';
import 'page.dart';
import 'pieces.dart';

class PerchServerStep extends StatelessWidget {
  const PerchServerStep(
    this.director, {
    required this.server,
    required this.busy,
    required this.locked,
    required this.connect,
    required this.retry,
    this.edited,
    this.scan,
    this.focus,
    this.problem,
    super.key,
  });
  final PerchDirector director;
  final TextEditingController server;
  final bool busy, locked;
  final String? problem;
  final VoidCallback connect, retry;
  final VoidCallback? edited, scan;
  final FocusNode? focus;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return PerchPage(
      director,
      step: PerchStep.server,
      title: w.setupConnectTitle,
      subtitle: ExcludeSemantics(child: PerchSubtitle(w.setupConnectTitle)),
      form: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          PerchGroup([
            PerchField(
              director: director,
              controller: server,
              focusNode: focus,
              label: w.settingsServerAddress,
              enabled: !busy && !locked,
              keyboard: TextInputType.url,
              action: TextInputAction.go,
              submit: connect,
              changed: edited,
            ),
          ]),
          gap(14),
          PerchButton(
            locked
                ? w.commonTryAgain
                : busy
                ? w.setupConnecting
                : w.perchConnect,
            busy
                ? null
                : locked
                ? retry
                : connect,
          ),
          if (scan case final open? when !locked) ...[
            gap(10),
            PerchScanButton(busy ? null : open),
          ],
          Padding(
            padding: const EdgeInsets.fromLTRB(14, 14, 14, 0),
            child: PerchMessage(
              problem ?? w.perchServerHint,
              wrong: problem != null,
            ),
          ),
        ],
      ),
      foot: PerchFoot([PerchLink(w.perchWhere, () => _explain(context))]),
    );
  }
}

class PerchScanButton extends StatelessWidget {
  const PerchScanButton(this.run, {super.key});
  final VoidCallback? run;
  @override
  Widget build(BuildContext context) => PerchButton(
    context.words.perchScan,
    run,
    main: false,
    icon: CustomPaint(
      size: const Size.square(22),
      painter: PerchScanMark(perchPalette(context).ink),
    ),
  );
}

class PerchScanMark extends CustomPainter {
  const PerchScanMark(this.ink);
  final Color ink;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.scale(size.width / 24);
    const round = Radius.circular(2.5);
    final frame = Path()
      ..moveTo(3, 8)
      ..lineTo(3, 5.5)
      ..arcToPoint(const Offset(5.5, 3), radius: round)
      ..lineTo(8, 3)
      ..moveTo(16, 3)
      ..lineTo(18.5, 3)
      ..arcToPoint(const Offset(21, 5.5), radius: round)
      ..lineTo(21, 8)
      ..moveTo(21, 16)
      ..lineTo(21, 18.5)
      ..arcToPoint(const Offset(18.5, 21), radius: round)
      ..lineTo(16, 21)
      ..moveTo(8, 21)
      ..lineTo(5.5, 21)
      ..arcToPoint(const Offset(3, 18.5), radius: round)
      ..lineTo(3, 16);
    final brush = Paint()..color = ink;
    canvas.drawPath(
      frame,
      Paint()
        ..color = ink
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round,
    );
    for (final (x, y, side) in const [
      (8.0, 8.0, 3.0),
      (13.5, 8.0, 2.5),
      (8.0, 13.5, 2.5),
      (14.0, 14.0, 2.0),
    ]) {
      canvas.drawRect(Rect.fromLTWH(x, y, side, side), brush);
    }
  }

  @override
  bool shouldRepaint(PerchScanMark oldDelegate) => oldDelegate.ink != ink;
}

Future<void> _explain(BuildContext context) => showReaderSheet<void>(
  context: context,
  constraints: const BoxConstraints(maxWidth: 520),
  backgroundColor: preferenceBackground(context, sheet: true),
  rounded: true,
  timing: SheetMotion.form,
  builder: (_) => const PerchAddressHelp(),
);

class PerchAddressHelp extends StatelessWidget {
  const PerchAddressHelp({super.key});
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return SafeArea(
      top: false,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          SettingsHeading(
            w.perchWhere,
            leading: circle(
              w.commonClose,
              Icons.close_rounded,
              () => Navigator.maybePop(context),
            ),
          ),
          Flexible(
            child: SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(16, 12, 16, 12),
              child: PhoneGroup([
                PhoneRow(
                  w.perchWhereInvited,
                  subtitle: w.perchWhereInvitedNote,
                ),
                PhoneRow(w.perchWhereOwner, subtitle: w.perchWhereOwnerNote),
              ]),
            ),
          ),
        ],
      ),
    );
  }
}
