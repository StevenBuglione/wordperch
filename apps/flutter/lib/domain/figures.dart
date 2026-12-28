final _marks = RegExp(r'(?<=\d)[.,](?=\d)');
final _share = RegExp(r'(?<=\d)%');

String figuresIn(String language, String written) => language == 'es'
    ? written
          .replaceAllMapped(_marks, (m) => m[0] == '.' ? ',' : '.')
          .replaceAll(_share, '\u00a0%')
    : written;

String groupedCount(int n) => n.toString().replaceAllMapped(
  RegExp(r'(\d)(?=(\d{3})+$)'),
  (m) => '${m[1]},',
);
