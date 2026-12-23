import { Head, useForm, usePage } from '@inertiajs/react';
import { type FormEvent, useEffect, useMemo, useState } from 'react';

interface PhotoCard {
    id: number;
    url: string;
}

interface Props {
    photos: PhotoCard[];
}

export default function Index({ photos }: Props) {
    // Inertia sends the form as multipart/form-data on its own when the data
    // holds a File, so no extra option is needed.
    const { data, setData, post, processing, errors, reset, clearErrors } = useForm<{ photo: File | null }>({
        photo: null,
    });
    const { flash } = usePage();
    const success = typeof flash.success === 'string' ? flash.success : undefined;

    // A local preview of the chosen file, so a duplicate can be shown next to
    // the photo it matched.
    const [preview, setPreview] = useState<string | null>(null);
    // A browser file input can't be cleared through React state, so a new
    // key after each upload remounts it empty.
    const [inputKey, setInputKey] = useState(0);
    useEffect(() => {
        if (!data.photo) {
            setPreview(null);
            return;
        }
        const url = URL.createObjectURL(data.photo);
        setPreview(url);
        return () => URL.revokeObjectURL(url);
    }, [data.photo]);

    // The NotDuplicate message names the match: "... existing image (#12)."
    const matched = useMemo(() => {
        const id = errors.photo?.match(/#(\d+)/)?.[1];
        return id ? photos.find((photo) => photo.id === Number(id)) : undefined;
    }, [errors.photo, photos]);

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/photos', {
            preserveScroll: true,
            onSuccess: () => {
                reset('photo');
                setInputKey((key) => key + 1);
            },
        });
    }

    return (
        <>
            <Head title="image-twins demo" />

            <div className="min-h-screen bg-[#FDFDFC] p-6 text-[#1b1b18] lg:p-10 dark:bg-[#0a0a0a] dark:text-[#EDEDEC]">
                <main className="mx-auto flex max-w-4xl flex-col gap-8">
                    <header>
                        <h1 className="text-xl font-semibold">image-twins</h1>
                        <p className="text-sm text-[#706f6c] dark:text-[#A1A09A]">
                            Upload a photo. Upload it again resized, recompressed, watermarked, mirrored or rotated, and
                            it gets rejected as a duplicate.
                        </p>
                    </header>

                    <form
                        onSubmit={submit}
                        className="flex flex-col gap-4 rounded-lg bg-white p-6 shadow-[inset_0px_0px_0px_1px_rgba(26,26,0,0.16)] dark:bg-[#161615] dark:shadow-[inset_0px_0px_0px_1px_#fffaed2d]"
                    >
                        <label className="flex flex-col gap-2 text-sm font-medium">
                            Photo
                            <input
                                key={inputKey}
                                type="file"
                                name="photo"
                                accept="image/*"
                                onChange={(event) => {
                                    clearErrors();
                                    setData('photo', event.target.files?.[0] ?? null);
                                }}
                                className="text-sm file:mr-4 file:rounded-sm file:border-0 file:bg-[#1b1b18] file:px-4 file:py-1.5 file:text-white dark:file:bg-[#eeeeec] dark:file:text-[#1C1C1A]"
                            />
                        </label>

                        <button
                            type="submit"
                            disabled={!data.photo || processing}
                            className="self-start rounded-sm bg-[#1b1b18] px-5 py-1.5 text-sm text-white disabled:opacity-40 dark:bg-[#eeeeec] dark:text-[#1C1C1A]"
                        >
                            {processing ? 'Checking…' : 'Upload'}
                        </button>

                        {success && !errors.photo && (
                            <p role="status" className="text-sm text-green-700 dark:text-green-400">
                                {success}
                            </p>
                        )}

                        {errors.photo && (
                            <div role="alert" className="flex flex-col gap-3">
                                <p className="text-sm text-[#F53003]">{errors.photo}</p>
                                {matched && preview && (
                                    <div className="grid grid-cols-2 gap-4">
                                        <Figure src={preview} caption="Your upload" />
                                        <Figure src={matched.url} caption={`Already here as #${matched.id}`} />
                                    </div>
                                )}
                            </div>
                        )}
                    </form>

                    <section>
                        <h2 className="mb-3 text-sm font-medium">
                            {photos.length === 0
                                ? 'No photos yet'
                                : `${photos.length} ${photos.length === 1 ? 'photo' : 'photos'}`}
                        </h2>
                        <ul className="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4">
                            {photos.map((photo) => (
                                <li
                                    key={photo.id}
                                    className={
                                        photo.id === matched?.id ? 'rounded-md ring-2 ring-[#F53003]' : undefined
                                    }
                                >
                                    <Figure src={photo.url} caption={`#${photo.id}`} />
                                </li>
                            ))}
                        </ul>
                    </section>
                </main>
            </div>
        </>
    );
}

function Figure({ src, caption }: { src: string; caption: string }) {
    return (
        <figure className="flex flex-col gap-1">
            <img src={src} alt={caption} className="aspect-square w-full rounded-md object-cover" />
            <figcaption className="text-xs text-[#706f6c] dark:text-[#A1A09A]">{caption}</figcaption>
        </figure>
    );
}
