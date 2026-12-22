# Sourced by the fetch scripts.
# Usage: unpack_zip ARCHIVE FOLDER [MEMBER...]   (without members: everything)
unpack_zip() {
    zip_file=$1
    zip_folder=$2
    shift 2
    mkdir -p "$zip_folder"
    if command -v unzip >/dev/null; then
        unzip -q -o "$zip_file" "$@" -d "$zip_folder"
    elif command -v cygpath >/dev/null; then
        # Git for Windows may come without unzip; the tar.exe of Windows reads ZIP archives.
        "$(cygpath -S)/tar.exe" -xf "$zip_file" -C "$zip_folder" "$@"
    else
        echo "unzip not found; install it to unpack $zip_file" >&2
        return 1
    fi
}
