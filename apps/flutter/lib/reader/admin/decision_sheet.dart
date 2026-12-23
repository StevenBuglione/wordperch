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
      for (final part in parts) ...[
        gap(12),
        text(part, PhoneType.row, tracking: -.12, height: 1.35),
      ],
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
