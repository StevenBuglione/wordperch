final _marks = RegExp(r'(?<=\d)[.,](?=\d)');
final _share = RegExp(r'(?<=\d)%');

String figuresIn(String language, String written) => language == 'es'
    ? written
          .replaceAllMapped(_marks, (m) => m[0] == '.' ? ',' : '.')
          .replaceAll(_share, '\u00a0%')
    : written;
