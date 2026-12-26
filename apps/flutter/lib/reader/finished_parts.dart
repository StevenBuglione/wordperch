import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/couch/button.dart';
import 'components.dart';
import 'i18n/language.dart';

Map<String, String> ratingNames(ReaderStrings words) => {
  'loved': words.libraryFinishedLoved,
  'liked': words.libraryFinishedLiked,
  'not': words.libraryFinishedNotForMe,
};

class RatingChoices extends StatelessWidget {
  const RatingChoices(
    this.rating,
    this.choose, {
    required this.size,
    this.busy = false,
    super.key,
  });
  final String? rating;
  final ValueChanged<String> choose;
  final double size;
  final bool busy;

  @override
  Widget build(BuildContext context) {
    final names = ratingNames(context.words).entries;
    if (displayOf(context).couch) {
      return Wrap(
        spacing: 24,
        runSpacing: 24,
        alignment: WrapAlignment.center,
        children: [
          for (final MapEntry(:key, :value) in names)
            Semantics(
              selected: rating == key,
              child: CouchButton(
                value,
                rating == key ? Icons.check : null,
                () => busy ? null : choose(key),
                first: key == 'loved',
              ),
            ),
        ],
      );
    }
    return Wrap(
      spacing: 8,
      runSpacing: 6,
      alignment: WrapAlignment.center,
      children: [
        for (final MapEntry(:key, :value) in names)
          ChoiceChip(
            label: Text(value, style: TextStyle(fontSize: size)),
            selected: rating == key,
            onSelected: busy ? null : (_) => choose(key),
          ),
      ],
    );
  }
}

class FinishedStep extends StatelessWidget {
  const FinishedStep(
    this.name,
    this.icon,
    this.run, {
    this.primary = false,
    super.key,
  });
  final String name;
  final IconData? icon;
  final VoidCallback run;
  final bool primary;

  @override
  Widget build(BuildContext context) => displayOf(context).couch
      ? CouchButton(name, icon, run)
      : action(name, icon, run, primary: primary);
}
