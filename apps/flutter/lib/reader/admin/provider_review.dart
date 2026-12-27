import 'package:material_ui/material_ui.dart';

import '../../ui/reader_sheet.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import 'common.dart';

Future<bool> reviewProvider(
  BuildContext context,
  Worded title,
  List<String> terms,
  Worded accept,
) async {
  if (!displayOf(context).readerChrome) {
    return confirm(context, title, (_) => terms.join('\n\n'), accept);
  }
  final approved = await showReaderSheet<bool>(
    context: context,
    constraints: readingSheetConstraints(context),
    rounded: true,
    timing: SheetMotion.form,
    backgroundColor: Tones.of(context).raised,
    builder: (c) => SafeArea(
      top: false,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          const SheetGrip(),
          SettingsHeading(
            c.words.clientReviewTerms,
            leading: circle(
              c.words.commonCancel,
              Icons.close,
              () => Navigator.pop(c, false),
            ),
          ),
          Flexible(
            child: ListView(
              shrinkWrap: true,
              padding: EdgeInsets.fromLTRB(
                onPhone(context, UiEdge.page, 24),
                16,
                onPhone(context, UiEdge.page, 24),
                24,
              ),
              children: [
                Semantics(
                  header: true,
                  child: text(
                    title(c.words),
                    23,
                    bold: true,
                    phone: PhoneText.heading,
                  ),
                ),
                for (final term in terms) ...[
                  gap(18),
                  text(term, 17, height: 1.36),
                ],
                gap(26),
                FilledButton(
                  style: FilledButton.styleFrom(
                    minimumSize: const Size(44, 52),
                    visualDensity: VisualDensity.standard,
                    padding: const EdgeInsets.symmetric(
                      horizontal: 18,
                      vertical: 15,
                    ),
                  ),
                  onPressed: () => Navigator.pop(c, true),
                  child: Text(
                    accept(c.words),
                    textAlign: TextAlign.center,
                    style: const TextStyle(fontSize: 17, height: 1.23),
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    ),
  );
  return approved == true;
}
