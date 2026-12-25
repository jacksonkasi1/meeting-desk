//! What the application itself says in an answer, in the person's language as
//! far as it knows it, and otherwise in English.

use super::alike::Alike;
use super::small_talk::SmallTalk;

fn pick(language: &str, english: String, tamil: String, hindi: String) -> String {
    match language {
        "Tamil" => tamil,
        "Hindi" => hindi,
        _ => plural(&english),
    }
}

/// "1 change(s)" becomes "1 change", and "2 change(s)" "2 changes".
fn plural(text: &str) -> String {
    let mut out = String::new();
    let mut one = false;
    for word in text.split_inclusive(' ') {
        if let Ok(n) = word.trim().parse::<usize>() {
            one = n == 1;
        }
        out.push_str(&word.replace("(s)", if one { "" } else { "s" }));
    }
    out
}

macro_rules! say {
    ($(#[$doc:meta])* $name:ident($($arg:ident: $kind:ty),*) $en:literal $ta:literal $hi:literal) => {
        $(#[$doc])*
        pub fn $name(language: &str $(, $arg: $kind)*) -> String {
            pick(language, format!($en), format!($ta), format!($hi))
        }
    };
}

say!(too_long()
    "This is too long for the chosen summary model. Ask about less at once, or choose another model in AI Models."
    "தேர்ந்தெடுத்த மாடலுக்கு இது மிக நீளமானது. குறைவாகக் கேளுங்கள், அல்லது AI Models-இல் வேறு மாடலைத் தேர்ந்தெடுங்கள்."
    "चुने हुए मॉडल के लिए यह बहुत लंबा है। एक बार में कम पूछें, या AI Models में दूसरा मॉडल चुनें।");
say!(no_meetings()
    "There are no meetings here to look at."
    "பார்ப்பதற்கு இங்கே கூட்டங்கள் எதுவும் இல்லை."
    "यहाँ देखने के लिए कोई मीटिंग नहीं है।");
say!(still_recording()
    "This meeting is still being recorded. Its summary, transcript and speakers can be changed once the recording has ended and is transcribed. I can already answer questions about it and write in your notes."
    "இந்தக் கூட்டம் இன்னும் பதிவாகிறது. பதிவு முடிந்து உரையான பிறகு அதன் சுருக்கம், உரைப்பதிவு, பேச்சாளர்களை மாற்றலாம். இப்போதே அதைப் பற்றிய கேள்விகளுக்குப் பதிலளிக்கவும், உங்கள் குறிப்புகளில் எழுதவும் முடியும்."
    "यह मीटिंग अभी रिकॉर्ड हो रही है। रिकॉर्डिंग खत्म होकर ट्रांसक्रिप्ट बनने के बाद उसका सारांश, ट्रांसक्रिप्ट और वक्ता बदले जा सकते हैं। उसके बारे में सवालों के जवाब और आपके नोट्स में लिखना अभी भी हो सकता है।");
say!(nothing_heard()
    "I have no words of this recording to read yet. They come from the live transcript: if it is on, ask again in a moment, and otherwise after the recording."
    "இந்தப் பதிவில் படிக்க இன்னும் சொற்கள் இல்லை. அவை நேரடி உரையிலிருந்து வருகின்றன: அது இயக்கத்தில் இருந்தால் சிறிது நேரத்தில், இல்லையென்றால் பதிவுக்குப் பிறகு மீண்டும் கேளுங்கள்."
    "इस रिकॉर्डिंग के शब्द अभी पढ़ने को नहीं हैं। वे लाइव ट्रांसक्रिप्ट से आते हैं: वह चालू हो तो थोड़ी देर में, नहीं तो रिकॉर्डिंग के बाद फिर पूछें।");
say!(only_a_few_words()
    "Only a few words were heard so far:"
    "இதுவரை சில சொற்கள் மட்டுமே கேட்டன:"
    "अब तक बस कुछ शब्द सुनाई दिए:");
say!(unsure()
    "I am not sure what you mean. Ask about something in your meetings, such as “What was decided?”"
    "நீங்கள் கேட்பது புரியவில்லை. கூட்டத்தில் பேசியதைப் பற்றிக் கேளுங்கள், எடுத்துக்காட்டாக “என்ன முடிவு எடுத்தார்கள்?”"
    "मैं समझ नहीं पाया। मीटिंग की किसी बात के बारे में पूछें, जैसे “क्या तय हुआ?”");
say!(hello()
    "Hi!"
    "வணக்கம்!"
    "नमस्ते!");
say!(welcome()
    "You're welcome. Ask me whenever you need something."
    "மகிழ்ச்சி. உங்கள் கூட்டங்களைப் பற்றி எப்போது வேண்டுமானாலும் கேளுங்கள்."
    "खुशी हुई। अपनी मीटिंग के बारे में जब चाहें पूछें।");
say!(can_do()
    "Ask me about your meetings or about anything else. I can also write texts, and change summaries, notes and titles when you ask."
    "உங்கள் கூட்டங்களைப் பற்றியும் வேறு எதைப் பற்றியும் கேளுங்கள். மின்னஞ்சல் எழுதுவேன், நீங்கள் கேட்டால் சுருக்கம், குறிப்புகள், தலைப்புகளை மாற்றுவேன்."
    "अपनी मीटिंग या किसी भी और बात के बारे में पूछें। मैं ईमेल लिख सकता हूँ, और आपके कहने पर सारांश, नोट्स और शीर्षक बदल सकता हूँ।");
say!(can_do_now()
    "I follow this recording. Ask “What did I miss?”, or tell me what to write in your notes."
    "இந்தப் பதிவை நான் கவனிக்கிறேன். “நான் என்ன தவறவிட்டேன்?” என்று கேளுங்கள், அல்லது குறிப்புகளில் என்ன எழுத வேண்டும் என்று சொல்லுங்கள்."
    "मैं इस रिकॉर्डिंग को सुन रहा हूँ। पूछें “मुझसे क्या छूट गया?”, या बताएँ कि नोट्स में क्या लिखना है।");

/// To "hi" and "thanks", with a hint at what can be asked.
pub fn small_talk(language: &str, kind: SmallTalk, recording: bool) -> String {
    let can = match recording {
        true => can_do_now(language),
        false => can_do(language),
    };
    match kind {
        SmallTalk::Greeting => format!("{} {can}", hello(language)),
        SmallTalk::Thanks => welcome(language),
        SmallTalk::Help => can,
    }
}

say!(which_meeting()
    "Which meeting do you mean? Open it, or write its title, and ask again."
    "எந்தக் கூட்டம்? அதைத் திறந்து அல்லது அதன் தலைப்பை எழுதி மீண்டும் கேளுங்கள்."
    "कौन सी मीटिंग? उसे खोलकर या उसका शीर्षक लिखकर फिर से पूछें।");
say!(not_understood()
    "I could not work out what to change. Try saying it in one short sentence, with the exact words or names."
    "எதை மாற்ற வேண்டும் என்று புரியவில்லை. சரியான சொற்கள் அல்லது பெயர்களுடன் ஒரு சிறிய வாக்கியமாகச் சொல்லுங்கள்."
    "क्या बदलना है, यह समझ नहीं आया। सही शब्दों या नामों के साथ एक छोटे वाक्य में लिखें।");
say!(nothing_to_change()
    "I looked at it and found nothing to change."
    "பார்த்தேன்; மாற்ற எதுவும் இல்லை."
    "मैंने देखा, बदलने लायक कुछ नहीं मिला।");
say!(closest_name(asked: &str, said: &str)
    "I didn't find “{asked}”. The closest name in these meetings is “{said}”, so I looked for that."
    "“{asked}” இல்லை. இந்தக் கூட்டங்களில் அதற்கு நெருக்கமான பெயர் “{said}”; அதைத் தேடினேன்."
    "“{asked}” नहीं मिला। इन मीटिंग में सबसे मिलता-जुलता नाम “{said}” है, इसलिए मैंने उसे खोजा।");
say!(also_similar(said: &str)
    "I also looked for a similar name: “{said}”."
    "இதே போன்ற பெயரையும் தேடினேன்: “{said}”."
    "मैंने मिलता-जुलता नाम भी खोजा: “{said}”।");

/// Tells which spelling the answer is about, for the person to notice when
/// somebody else was meant.
pub fn names_alike<'a>(language: &str, names: impl Iterator<Item = &'a Alike>) -> String {
    names
        .map(|n| {
            let said = n.said.join("”, “");
            let line = match n.missing {
                true => closest_name(language, &n.asked, &said),
                false => also_similar(language, &said),
            };
            format!("{line}\n\n")
        })
        .collect()
}
say!(pictures_unseen(model: &str)
    "{model} cannot see pictures, so I can't tell what the pictures in your notes show. The models of Codex can: choose one in the menu below the question field and ask again. The pictures are then sent to OpenAI."
    "{model} மாடலால் படங்களைப் பார்க்க முடியாது, அதனால் உங்கள் குறிப்புகளில் உள்ள படங்கள் எதைக் காட்டுகின்றன என்று சொல்ல முடியவில்லை. Codex மாடல்களால் முடியும்: கேள்விப் பெட்டிக்குக் கீழே உள்ள மெனுவில் ஒன்றைத் தேர்ந்தெடுத்து மீண்டும் கேளுங்கள். அப்போது படங்கள் OpenAI-க்கு அனுப்பப்படும்."
    "{model} तस्वीरें नहीं देख सकता, इसलिए मैं नहीं बता सकता कि आपके नोट्स की तस्वीरों में क्या है। Codex के मॉडल देख सकते हैं: सवाल के बॉक्स के नीचे के मेन्यू में एक चुनें और फिर पूछें। तब तस्वीरें OpenAI को भेजी जाती हैं।");
say!(pictures_not_allowed()
    "I may not look at the pictures in your notes yet. In AI Models, turn on “Let it see pictures in your notes”, then ask again."
    "உங்கள் குறிப்புகளில் உள்ள படங்களைப் பார்க்க எனக்கு இன்னும் அனுமதி இல்லை. AI Models-இல் “Let it see pictures in your notes” என்பதை இயக்கி மீண்டும் கேளுங்கள்."
    "मुझे अभी आपके नोट्स की तस्वीरें देखने की अनुमति नहीं है। AI Models में “Let it see pictures in your notes” चालू करें, फिर पूछें।");
say!(pictures_left_out(n: usize)
    "I did not look at {n} more picture(s) in the notes: too many or too large at once, or GIFs."
    "குறிப்புகளில் மேலும் {n} படங்களை நான் பார்க்கவில்லை: ஒரே நேரத்தில் மிக அதிகம் அல்லது மிகப் பெரியவை, அல்லது GIF."
    "नोट्स की {n} और तस्वीरें मैंने नहीं देखीं: एक बार में बहुत ज़्यादा या बहुत बड़ी, या GIF।");
say!(nothing_said()
    "There is no transcript to read yet."
    "படிக்க இன்னும் உரைப்பதிவு இல்லை."
    "पढ़ने के लिए अभी कोई ट्रांसक्रिप्ट नहीं है।");

say!(no_summary()
    "This meeting has no summary yet. I can write one first."
    "இந்தக் கூட்டத்திற்கு இன்னும் சுருக்கம் இல்லை. முதலில் ஒன்றை எழுதலாம்."
    "इस मीटिंग का सारांश अभी नहीं है। पहले एक लिखा जा सकता है।");
say!(summary_changed(n: usize)
    "Here is the changed summary, with {n} changed line(s)."
    "மாற்றப்பட்ட சுருக்கம் இதோ. மாறிய வரிகள்: {n}."
    "बदला हुआ सारांश यहाँ है। बदली हुई पंक्तियाँ: {n}।");
say!(not_translated(n: usize)
    "I could not translate {n} line(s) safely. What I could not translate stays as it was."
    "{n} வரியை நம்பகமாக மொழிபெயர்க்க முடியவில்லை; அது அப்படியே உள்ளது."
    "{n} पंक्ति का भरोसेमंद अनुवाद नहीं हो सका; वह वैसी ही है।");
say!(check_translation()
    "Please check the translation: a small model makes mistakes in it."
    "மொழிபெயர்ப்பைச் சரிபாருங்கள்: சிறிய மாடல் அதில் தவறுகள் செய்யும்."
    "अनुवाद जाँच लें: छोटा मॉडल इसमें गलतियाँ करता है।");
say!(selection_lost()
    "I could not find the selected text there any more. Select it again and ask once more."
    "தேர்ந்தெடுத்த உரையை அங்கே காணவில்லை. மீண்டும் தேர்ந்தெடுத்துக் கேளுங்கள்."
    "चुना हुआ टेक्स्ट अब वहाँ नहीं मिला। उसे फिर से चुनकर पूछें।");

say!(note_added()
    "Here is the text for your notes."
    "உங்கள் குறிப்புகளுக்கான உரை இதோ."
    "आपके नोट्स के लिए टेक्स्ट यह है।");
say!(note_changed(n: usize)
    "I propose {n} change(s) to your notes."
    "உங்கள் குறிப்புகளில் {n} மாற்றம் முன்மொழிகிறேன்."
    "मैं आपके नोट्स में {n} बदलाव सुझाता हूँ।");
say!(only_the_last(n: usize)
    "These are only the last {n} passages, so that the live words keep up."
    "நேரடி உரை பின்தங்காமல் இருக்க, கடைசி {n} பகுதிகள் மட்டும்."
    "ये केवल आखिरी {n} हिस्से हैं, ताकि लाइव टेक्स्ट पीछे न रहे।");
say!(note_cut(n: usize)
    "That is as much as I change at once: only the first {n} places were looked at."
    "ஒரே நேரத்தில் இவ்வளவுதான் மாற்ற முடியும்: முதல் {n} இடங்கள் மட்டுமே பார்க்கப்பட்டன."
    "एक बार में इतना ही बदल सकता हूँ: केवल पहली {n} जगहें देखी गईं।");
say!(no_notes()
    "There is nothing in the notes of this meeting yet."
    "இந்தக் கூட்டத்தின் குறிப்புகளில் இன்னும் எதுவும் இல்லை."
    "इस मीटिंग के नोट्स में अभी कुछ नहीं है।");

say!(folder_exists(name: &str)
    "There is already a folder called “{name}”."
    "“{name}” என்ற கோப்புறை ஏற்கனவே உள்ளது."
    "“{name}” नाम का फ़ोल्डर पहले से है।");
say!(folder_new(name: &str)
    "I can create the folder “{name}”."
    "“{name}” என்ற கோப்புறையை உருவாக்கலாம்."
    "“{name}” फ़ोल्डर बनाया जा सकता है।");
say!(folder_unknown(names: &str)
    "I could not tell which folder you mean. The folders are: {names}."
    "எந்தக் கோப்புறை என்று தெரியவில்லை. உள்ள கோப்புறைகள்: {names}."
    "कौन सा फ़ोल्डर, यह समझ नहीं आया। मौजूद फ़ोल्डर: {names}।");
say!(no_folders()
    "There are no folders yet."
    "இன்னும் கோப்புறைகள் இல்லை."
    "अभी कोई फ़ोल्डर नहीं है।");
say!(folder_renamed(from: &str, to: &str)
    "I can rename the folder “{from}” to “{to}”."
    "“{from}” கோப்புறையின் பெயரை “{to}” என்று மாற்றலாம்."
    "“{from}” फ़ोल्डर का नाम “{to}” किया जा सकता है।");
say!(folder_deleted(name: &str)
    "I can delete the folder “{name}”. The meetings in it stay."
    "“{name}” கோப்புறையை நீக்கலாம். அதிலுள்ள கூட்டங்கள் அப்படியே இருக்கும்."
    "“{name}” फ़ोल्डर हटाया जा सकता है। उसकी मीटिंग बनी रहेंगी।");
say!(folder_out()
    "I cannot take a meeting out of its folder. Use “Move to folder” in the menu of the meeting."
    "ஒரு கூட்டத்தைக் கோப்புறையிலிருந்து வெளியே எடுக்க என்னால் முடியாது. கூட்டத்தின் மெனுவில் உள்ளதைப் பயன்படுத்துங்கள்."
    "मैं मीटिंग को फ़ोल्डर से बाहर नहीं निकाल सकता। मीटिंग के मेनू का उपयोग करें।");
say!(library(changes: usize, looked: usize)
    "I looked at {looked} meeting(s) and propose changes to {changes}."
    "{looked} கூட்டங்களைப் பார்த்தேன்; {changes} கூட்டத்திற்கு மாற்றங்களை முன்மொழிகிறேன்."
    "मैंने {looked} मीटिंग देखीं और {changes} में बदलाव सुझाता हूँ।");
say!(library_left(left: usize)
    "Left where they are, because no folder fits: {left}."
    "{left} எந்தக் கோப்புறைக்கும் பொருந்தவில்லை; அப்படியே இருக்கும்."
    "{left} किसी फ़ोल्डर में नहीं बैठतीं और वहीं रहेंगी।");
say!(library_nothing(looked: usize)
    "I looked at the titles, summaries and first words of {looked} meeting(s) and found none to change. Name the folders you want or the meetings you mean, for example: “Put the Coimbatore and Salem meetings in a folder called Branches”."
    "{looked} கூட்டங்களின் தலைப்பு, சுருக்கம், முதல் சொற்களைப் பார்த்தேன்; மாற்ற எதுவும் கிடைக்கவில்லை. வேண்டிய கோப்புறைகளையோ கூட்டங்களையோ பெயரிட்டுச் சொல்லுங்கள்."
    "मैंने {looked} मीटिंग के शीर्षक, सारांश और पहले शब्द देखे, बदलने लायक कुछ नहीं मिला। जो फ़ोल्डर या मीटिंग चाहिए, उनके नाम लिखें।");
say!(titles_left(left: usize)
    "Not renamed, because there are no words in them: {left}."
    "சொற்கள் எதுவும் இல்லாததால் பெயர் மாற்றாதவை: {left}."
    "कोई शब्द न होने से नाम नहीं बदला: {left}।");
say!(title_not_found()
    "I could not find a better title in what was said. Tell me the one you want, for example: “Rename this to Rent talk”."
    "பேசியதில் சிறந்த தலைப்பு கிடைக்கவில்லை. வேண்டிய தலைப்பைச் சொல்லுங்கள்."
    "कही गई बातों में बेहतर शीर्षक नहीं मिला। मनचाहा शीर्षक बताएं।");
say!(titles_fine(looked: usize)
    "I looked at {looked} meeting(s). Their titles already say what they are about. To change one, tell me which and the new title."
    "{looked} கூட்டங்களைப் பார்த்தேன். அவற்றின் தலைப்புகள் ஏற்கனவே தெளிவாக உள்ளன. ஒன்றை மாற்ற, எது என்றும் புதிய தலைப்பையும் சொல்லுங்கள்."
    "मैंने {looked} मीटिंग देखीं। उनके शीर्षक पहले से साफ़ हैं। किसी को बदलने के लिए उसका नाम और नया शीर्षक बताएं।");
say!(titles_nothing(left: usize)
    "The other meetings already have names. There are no words in {left} meeting(s), so I have nothing to name them after. Open one and tell me the name you want."
    "மற்ற கூட்டங்களுக்கு ஏற்கனவே பெயர் உள்ளது. {left} கூட்டங்களில் சொற்கள் எதுவும் இல்லை, அதனால் பெயர் வைக்க முடியவில்லை. ஒன்றைத் திறந்து வேண்டிய பெயரைச் சொல்லுங்கள்."
    "बाकी मीटिंग के नाम पहले से हैं। {left} मीटिंग में कोई शब्द नहीं हैं, इसलिए नाम नहीं दे सका। एक खोलें और मनचाहा नाम बताएं।");
say!(press_apply()
    "Nothing changes until you agree: use the button under my last answer."
    "நீங்கள் ஒப்புக்கொள்ளும் வரை எதுவும் மாறாது: என் கடைசிப் பதிலின் கீழுள்ள பொத்தானை அழுத்துங்கள்."
    "आपकी सहमति तक कुछ नहीं बदलता: मेरे पिछले जवाब के नीचे का बटन दबाएं।");
say!(small_model()
    "A larger summary model in AI Models sorts better."
    "AI Models-இல் பெரிய சுருக்க மாடல் இன்னும் நன்றாக வகைப்படுத்தும்."
    "AI Models में बड़ा सारांश मॉडल बेहतर छाँटता है।");
say!(nothing_then()
    "There are no meetings from that time."
    "அந்தக் காலத்தில் கூட்டங்கள் எதுவும் இல்லை."
    "उस समय की कोई मीटिंग नहीं है।");
say!(quick_note()
    "Quick Note"
    "விரைவுக் குறிப்பு"
    "त्वरित नोट");
say!(notes_found(count: usize)
    "Your own notes, from {count} place(s):"
    "உங்கள் குறிப்புகள், {count} இடங்களிலிருந்து:"
    "आपके अपने नोट्स, {count} जगहों से:");
say!(notes_close(what: &str)
    "None of your own notes mention “{what}”. These may be about it:"
    "உங்கள் சொந்தக் குறிப்புகள் எதிலும் “{what}” இல்லை. இவை அதைப் பற்றியதாக இருக்கலாம்:"
    "आपके अपने किसी नोट में “{what}” नहीं है। ये उसके बारे में हो सकते हैं:");
say!(more_notes(left: usize)
    "There are {left} more. Name a word or a time to see fewer."
    "இன்னும் {left} உள்ளன. குறைவாகப் பார்க்க ஒரு சொல்லையோ காலத்தையோ சொல்லுங்கள்."
    "{left} और हैं। कम देखने के लिए कोई शब्द या समय बताएं।");
say!(no_own_notes()
    "I found no notes of yours there."
    "அங்கே உங்கள் குறிப்புகள் எதுவும் இல்லை."
    "वहाँ आपके कोई नोट्स नहीं मिले।");
say!(no_own_notes_about(what: &str)
    "None of your own notes mention “{what}”. Ask “What was said about {what}?” to search the meetings."
    "உங்கள் குறிப்புகளில் “{what}” இல்லை. கூட்டங்களில் தேட “{what} பற்றி என்ன பேசினார்கள்?” என்று கேளுங்கள்."
    "आपके नोट्स में “{what}” नहीं है। मीटिंग में खोजने के लिए पूछें “{what} के बारे में क्या कहा गया?”");
say!(library_already()
    "The meetings I found are already named and sorted that way."
    "கண்ட கூட்டங்கள் ஏற்கனவே அப்படியே பெயரிடப்பட்டு வரிசைப்படுத்தப்பட்டுள்ளன."
    "मिली हुई मीटिंग पहले से ऐसी ही हैं।");
say!(only_here(looked: usize)
    "I only looked at the {looked} meeting(s) chosen for this conversation. Choose all meetings to organise the others too."
    "இந்த உரையாடலுக்குத் தேர்ந்தெடுத்த {looked} கூட்டத்தை மட்டுமே பார்த்தேன். மற்றவற்றுக்கும் எல்லாக் கூட்டங்களையும் தேர்ந்தெடுங்கள்."
    "मैंने केवल इस बातचीत के लिए चुनी {looked} मीटिंग देखीं। बाकी के लिए सभी मीटिंग चुनें।");
say!(title_proposed(title: &str)
    "I propose the title “{title}”."
    "“{title}” என்ற தலைப்பை முன்மொழிகிறேன்."
    "मैं “{title}” शीर्षक सुझाता हूँ।");

say!(speakers_named(n: usize)
    "I propose {n} change(s) to the speakers."
    "பேச்சாளர்களில் {n} மாற்றம் முன்மொழிகிறேன்."
    "मैं वक्ताओं में {n} बदलाव सुझाता हूँ।");
say!(speakers_unclear(names: &str)
    "I could not tell which speaker gets which name. The speakers are: {names}. Try “Speaker 1 is Asha”."
    "எந்தப் பேச்சாளருக்கு எந்தப் பெயர் என்று தெரியவில்லை. பேச்சாளர்கள்: {names}. “Speaker 1 என்பது ஆஷா” என்று எழுதுங்கள்."
    "किस वक्ता का क्या नाम है, यह समझ नहीं आया। वक्ता: {names}। “Speaker 1 आशा है” लिखकर देखें।");
say!(no_speakers()
    "This meeting has no speakers that could be named."
    "இந்தக் கூட்டத்தில் பெயரிடக்கூடிய பேச்சாளர்கள் இல்லை."
    "इस मीटिंग में नाम देने के लिए कोई वक्ता नहीं है।");

say!(passages(n: usize)
    "I propose corrections to {n} passage(s). The original stays in the version history."
    "{n} பகுதிக்குத் திருத்தம் முன்மொழிகிறேன். மூலம் பதிப்பு வரலாற்றில் இருக்கும்."
    "मैं {n} अंश में सुधार सुझाता हूँ। मूल पाठ संस्करण इतिहास में रहेगा।");
say!(passages_more(n: usize)
    "There are {n} more. Apply these first and ask again."
    "இன்னும் {n} உள்ளன. முதலில் இவற்றை ஏற்று மீண்டும் கேளுங்கள்."
    "{n} और हैं। पहले इन्हें लागू करें और फिर पूछें।");
say!(select_passage()
    "Select the passage in the transcript first, or say which word is wrong and what it should be, such as “Change Karoor to Karur in the transcript”."
    "முதலில் உரைப்பதிவில் பகுதியைத் தேர்ந்தெடுங்கள், அல்லது எந்தச் சொல் தவறு, சரியானது எது என்று சொல்லுங்கள்."
    "पहले ट्रांसक्रिप्ट में अंश चुनें, या बताएँ कि कौन सा शब्द गलत है और सही क्या है।");

say!(can_summarise(n: usize)
    "I can write a summary for {n} meeting(s). It starts when you apply this."
    "{n} கூட்டத்திற்குச் சுருக்கம் எழுதலாம். நீங்கள் ஏற்றதும் தொடங்கும்."
    "{n} मीटिंग का सारांश लिखा जा सकता है। आपके लागू करने पर शुरू होगा।");
say!(all_summarised()
    "All of these meetings have an up-to-date summary."
    "இந்தக் கூட்டங்கள் அனைத்துக்கும் புதிய சுருக்கம் உள்ளது."
    "इन सभी मीटिंग के सारांश मौजूद हैं।");
say!(can_transcribe(title: &str)
    "I can transcribe “{title}” again from its audio. The present transcript stays in the version history."
    "“{title}” கூட்டத்தை ஒலிப்பதிவிலிருந்து மீண்டும் எழுத்தாக்கலாம். தற்போதையது பதிப்பு வரலாற்றில் இருக்கும்."
    "“{title}” को ऑडियो से फिर से लिखा जा सकता है। मौजूदा ट्रांसक्रिप्ट संस्करण इतिहास में रहेगा।");
say!(no_audio()
    "The audio of this meeting is no longer there, so it cannot be transcribed again."
    "இந்தக் கூட்டத்தின் ஒலிப்பதிவு இப்போது இல்லை; மீண்டும் எழுத்தாக்க முடியாது."
    "इस मीटिंग का ऑडियो अब नहीं है, इसलिए इसे फिर से नहीं लिखा जा सकता।");
say!(can_delete(title: &str)
    "I can delete “{title}”. It stays in the Trash for 30 days, and you are asked once more."
    "“{title}” கூட்டத்தை நீக்கலாம். அது 30 நாட்கள் குப்பைத் தொட்டியில் இருக்கும்; மீண்டும் ஒருமுறை கேட்கப்படும்."
    "“{title}” को हटाया जा सकता है। यह 30 दिन ट्रैश में रहेगा, और आपसे एक बार फिर पूछा जाएगा।");
say!(delete_one_by_one()
    "I only propose deleting meetings one at a time. Open the meeting, or write its title, and ask again."
    "கூட்டங்களை ஒவ்வொன்றாக மட்டுமே நீக்க முன்மொழிவேன். கூட்டத்தைத் திறந்து அல்லது தலைப்பை எழுதி மீண்டும் கேளுங்கள்."
    "मैं मीटिंग एक-एक करके ही हटाने का सुझाव देता हूँ। मीटिंग खोलें या उसका शीर्षक लिखें और फिर पूछें।");

say!(found_place()
    "Here it is."
    "இதோ."
    "यह रहा।");
say!(no_place()
    "I could not find that. Try the title of the meeting or the name of the folder."
    "அதைக் கண்டுபிடிக்க முடியவில்லை. கூட்டத்தின் தலைப்பு அல்லது கோப்புறையின் பெயரை எழுதுங்கள்."
    "वह नहीं मिला। मीटिंग का शीर्षक या फ़ोल्डर का नाम लिखें।");

#[cfg(test)]
mod tests {
    #[test]
    fn the_person_s_language_is_used_and_english_otherwise() {
        assert!(super::found_place("Tamil").contains("இதோ"));
        assert_eq!(super::found_place("French"), super::found_place("English"));
        assert!(super::note_changed("English", 1).ends_with("1 change to your notes."));
        assert!(super::note_changed("English", 3).ends_with("3 changes to your notes."));
        assert!(super::folder_new("Hindi", "Rent").contains("“Rent”"));
    }
}
