import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'fixed_sheet.dart';

typedef DecisionPoint = ({String title, String text});

Future<bool> showDecision(
  BuildContext context,
  String title,
  List<String> parts,
  String confirm, {
  List<DecisionPoint> points = const [],
}) async {
  final agreed = await showFixedSheet<bool>(
    context,
    DecisionSheet(title, parts, confirm, points: points),
  );
  return agreed ?? false;
}

enum RemovalChoice { keep, everything }

Future<RemovalChoice?> showRemoval(
  BuildContext context,
  String title,
  List<String> parts, {
  required String keep,
  String? everything,
}) => showFixedSheet<RemovalChoice>(
  context,
  Builder(
    builder: (context) => FixedSheet(
      title,
      _paragraphs(parts),
      main: (
        label: keep,
        run: () => Navigator.pop(context, RemovalChoice.keep),
      ),
      danger: everything == null
          ? null
          : (
              label: everything,
              run: () => Navigator.pop(context, RemovalChoice.everything),
            ),
      second: (
        label: context.words.commonCancel,
        run: () => Navigator.pop(context),
      ),
    ),
  ),
);

List<Widget> _paragraphs(List<String> parts) => [
  for (final part in parts) ...[
    gap(12),
    text(part, PhoneType.row, tracking: -.12, height: 1.35),
  ],
];

class DecisionSheet extends StatelessWidget {
  const DecisionSheet(
    this.title,
    this.parts,
    this.confirm, {
    this.points = const [],
    super.key,
  });
  final String title, confirm;
  final List<String> parts;
  final List<DecisionPoint> points;

  @override
  Widget build(BuildContext context) => FixedSheet(
    title,
    [
      ..._paragraphs(parts),
      for (final point in points) ...[
        gap(18),
        MergeSemantics(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              text(
                point.title,
                PhoneType.row,
                weight: FontWeight.w600,
                tracking: -.12,
              ),
              gap(3),
              text(
                point.text,
                PhoneType.heading,
                color: muted,
                tracking: -.1,
                height: 1.35,
              ),
            ],
          ),
        ),
      ],
    ],
    main: (label: confirm, run: () => Navigator.pop(context, true)),
    second: (
      label: context.words.commonCancel,
      run: () => Navigator.pop(context, false),
    ),
  );
}
