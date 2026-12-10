/** A 3D file format the model viewer shows. */
export type ModelFormat = '3mf' | 'stl';

/** The format a file name shows in 3D, or `undefined` when its type has no 3D view. */
export function modelFormat(file: string): ModelFormat | undefined {
	const extension = file.split('.').pop()?.toLowerCase();
	return extension === '3mf' || extension === 'stl' ? extension : undefined;
}
