/** The languages Whisper recognises, by the code the backend expects. */
const names =
  "af:Afrikaans,sq:Albanian,am:Amharic,ar:Arabic,hy:Armenian,as:Assamese,az:Azerbaijani,ba:Bashkir,eu:Basque,be:Belarusian,bn:Bengali,bs:Bosnian,br:Breton,bg:Bulgarian,my:Burmese,yue:Cantonese,ca:Catalan,zh:Chinese,hr:Croatian,cs:Czech,da:Danish,nl:Dutch,en:English,et:Estonian,fo:Faroese,fi:Finnish,fr:French,gl:Galician,ka:Georgian,de:German,el:Greek,gu:Gujarati,ht:Haitian Creole,ha:Hausa,haw:Hawaiian,he:Hebrew,hi:Hindi,hu:Hungarian,is:Icelandic,id:Indonesian,it:Italian,ja:Japanese,jw:Javanese,kn:Kannada,kk:Kazakh,km:Khmer,ko:Korean,lo:Lao,la:Latin,lv:Latvian,ln:Lingala,lt:Lithuanian,lb:Luxembourgish,mk:Macedonian,mg:Malagasy,ms:Malay,ml:Malayalam,mt:Maltese,mi:Maori,mr:Marathi,mn:Mongolian,ne:Nepali,no:Norwegian,nn:Norwegian Nynorsk,oc:Occitan,ps:Pashto,fa:Persian,pl:Polish,pt:Portuguese,pa:Punjabi,ro:Romanian,ru:Russian,sa:Sanskrit,sr:Serbian,sn:Shona,sd:Sindhi,si:Sinhala,sk:Slovak,sl:Slovenian,so:Somali,es:Spanish,su:Sundanese,sw:Swahili,sv:Swedish,tl:Tagalog,tg:Tajik,ta:Tamil,tt:Tatar,te:Telugu,th:Thai,bo:Tibetan,tr:Turkish,tk:Turkmen,uk:Ukrainian,ur:Urdu,uz:Uzbek,vi:Vietnamese,cy:Welsh,yi:Yiddish,yo:Yoruba";

export interface Language {
  code: string;
  name: string;
}

export const LANGUAGES: Language[] = names.split(",").map((entry) => {
  const [code = "", name = ""] = entry.split(":");
  return { code, name };
});

export const QUICK_LANGUAGES = ["en", "hi", "ta"];

const byCode = new Map(LANGUAGES.map(({ code, name }) => [code, name]));

export function languageName(code: string): string {
  if (code === "multilingual") return "Multilingual";
  return byCode.get(code) ?? code;
}

/** "English, Hindi and Tamil". */
export function languageNames(names: string[]): string {
  if (names.length < 2) return names.join("");
  return `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;
}
